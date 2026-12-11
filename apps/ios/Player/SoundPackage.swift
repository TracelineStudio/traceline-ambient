import Combine
import Foundation
import Network

@MainActor
final class SoundPackage: ObservableObject {
    enum Phase: Equatable {
        case idle, checking, downloading(Int64), verifying, installing, cancelling, removing
        case failed(String), cancelled

        var canCancel: Bool {
            switch self {
            case .checking, .downloading, .verifying: true
            default: false
            }
        }

        var canChangeInstall: Bool {
            switch self {
            case .idle, .cancelled, .failed: true
            default: false
            }
        }
    }

    let release = SoundPackageRelease.current
    let disk: SoundPackageDisk
    @Published private(set) var phase = Phase.idle
    @Published private(set) var installed: SoundPackageDisk.Status?
    private var onWiFi = false
    private let network = NWPathMonitor()
    private var attempt: UUID?
    private var work: Task<Void, Never>?
    private var transfer: URLSession?
    private var cancelMessage: String?
    private var installRevision = 0

    init() {
        disk = SoundPackageDisk(release: release)
        network.pathUpdateHandler = { [weak self] path in
            #if targetEnvironment(simulator)
            // CoreSimulator reaches the internet through the Mac's route.
            let wifi = path.status == .satisfied
            #else
            let wifi = path.status == .satisfied && path.usesInterfaceType(.wifi)
                && !path.usesInterfaceType(.cellular) && !path.usesInterfaceType(.wiredEthernet)
            #endif
            DispatchQueue.main.async { self?.networkChanged(wifi) }
        }
        network.start(queue: DispatchQueue(label: "Sound package network"))
        Task { await refresh() }
    }

    deinit {
        network.cancel()
        transfer?.invalidateAndCancel()
        work?.cancel()
    }

    func refresh() async {
        guard phase.canChangeInstall else { return }
        let revision = installRevision
        let status = await disk.status()
        if !Task.isCancelled, phase.canChangeInstall, revision == installRevision { installed = status }
    }

    func download() {
        guard phase.canChangeInstall, installed != nil, installed != .installed, let release else { return }
        guard onWiFi else { phase = .failed(SoundPackageError.wifi.localizedDescription); return }
        let id = UUID()
        attempt = id
        phase = .checking
        work = Task {
            do {
                let stage = try await disk.stagingFile(for: id)
                try Task.checkCancellation()
                guard self.onWiFi else { throw SoundPackageError.wifi }
                beginTransfer(release.soundfont, stage: stage, id: id)
            } catch {
                finish(id, error: error)
            }
        }
    }

    func cancel() { cancel(message: nil) }

    func backgrounded() { cancel(message: "The download stopped when you left the app.") }

    private func networkChanged(_ wifi: Bool) {
        onWiFi = wifi
        if !wifi, case .downloading = phase { cancel(message: SoundPackageError.wifi.localizedDescription) }
    }

    private func cancel(message: String?) {
        guard phase.canCancel else { return }
        cancelMessage = message
        phase = .cancelling
        // The data task becomes a new download task after response admission.
        transfer?.invalidateAndCancel()
        work?.cancel()
    }

    func remove() {
        guard phase.canChangeInstall, installed == .installed || installed == .unusable else { return }
        phase = .removing
        installRevision += 1
        Task {
            do {
                try await disk.remove()
                installed = .absent
                phase = .idle
            } catch {
                phase = .failed(SoundPackageError.storage.localizedDescription)
            }
        }
    }

    private func beginTransfer(_ asset: SoundPackageRelease.Asset, stage: URL, id: UUID) {
        let delegate = SoundPackageDownload(asset: asset, stage: stage) { [weak self] event in
            DispatchQueue.main.async { self?.receive(event, stage: stage, id: id) }
        }
        var request = URLRequest(url: asset.url, cachePolicy: .reloadIgnoringLocalCacheData)
        request.allowsCellularAccess = false
        request.setValue("identity", forHTTPHeaderField: "Accept-Encoding")
        let session = SoundPackageDownload.session(delegate: delegate)
        let task = session.dataTask(with: request)
        transfer = session
        work = nil
        phase = .downloading(0)
        task.resume()
    }

    private func receive(_ event: SoundPackageDownload.Event, stage: URL, id: UUID) {
        guard attempt == id else { return }
        switch event {
        case .progress(let bytes):
            if case .downloading = phase { phase = .downloading(bytes) }
        case .complete(let result):
            transfer = nil
            let cancelled = phase == .cancelling
            if !cancelled, case .success = result { phase = .verifying }
            work = Task {
                do {
                    _ = try result.get()
                    if cancelled { throw CancellationError() }
                    try Task.checkCancellation()
                    let validated = try await disk.validate(stage)
                    try Task.checkCancellation()
                    // Once the rename is queued, Cancel must not report that
                    // it prevented an install that has already committed.
                    phase = .installing
                    installRevision += 1
                    try await disk.install(validated)
                    installed = .installed
                    finish(id)
                } catch {
                    await disk.discard(stage)
                    finish(id, error: error)
                }
            }
        }
    }

    private func finish(_ id: UUID, error: Error? = nil) {
        guard attempt == id else { return }
        if phase == .cancelling {
            phase = cancelMessage.map(Phase.failed) ?? .cancelled
        } else if let error {
            phase = .failed(SoundPackageError.message(for: error))
        } else {
            phase = .idle
        }
        cancelMessage = nil
        work = nil
        attempt = nil
    }
}
