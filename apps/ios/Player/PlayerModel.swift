import AVFAudio
import Combine
import MediaPlayer
import UIKit

@MainActor
final class PlayerModel: ObservableObject {
    enum State: String { case stopped = "Stopped", playing = "Playing", paused = "Paused" }

    let library = Library()
    @Published private(set) var work = Work(Score.attic)
    @Published private(set) var partIndex = 0
    @Published private(set) var state = State.stopped
    @Published private(set) var elapsed: TimeInterval = 0
    @Published private(set) var error: String?
    @Published private(set) var documentError: String?
    @Published private(set) var openingDocument = false
    @Published private(set) var preparing = false
    @Published private(set) var activeSounds: PreparedAudio.Sounds?
    @Published private var resumeAfterInterruption = false
    var canStop: Bool { state != .stopped || preparing || resumeAfterInterruption }
    let soundPackage = SoundPackage()
    #if DEBUG
    let probe = ProcessInfo.processInfo.arguments.contains("--observe-mixer") ? TAMixerProbe() : nil
    @Published private(set) var outputReport = "0,0,0,0"
    @Published private(set) var stoppedAtDrain: UInt32 = 0
    @Published private(set) var stopPosition = "0|0"

    var metadataElapsed: TimeInterval {
        MPNowPlayingInfoCenter.default().nowPlayingInfo?[MPNowPlayingInfoPropertyElapsedPlaybackTime]
            as? TimeInterval ?? -1
    }

    var metadataReport: String {
        guard let info = MPNowPlayingInfoCenter.default().nowPlayingInfo else { return "None" }
        return [MPMediaItemPropertyTitle, MPMediaItemPropertyAlbumTitle,
                MPNowPlayingInfoPropertyPlaybackQueueIndex, MPNowPlayingInfoPropertyPlaybackQueueCount]
            .map { info[$0].map { String(describing: $0) } ?? "—" }.joined(separator: "|")
    }

    var metadataArtworkReport: String {
        guard let info = MPNowPlayingInfoCenter.default().nowPlayingInfo else { return "None" }
        guard let artwork = info[MPMediaItemPropertyArtwork] as? MPMediaItemArtwork else { return "Missing" }
        guard let preview = artwork.image(at: CGSize(width: 24, height: 24)) else { return "No preview" }
        let artist = info[MPMediaItemPropertyArtist] as? String ?? "—"
        let rate = info[MPNowPlayingInfoPropertyPlaybackRate] as? Double ?? -1
        return "\(artwork.bounds.width)×\(artwork.bounds.height) → \(preview.size.width)×\(preview.size.height) | \(artist) | \(rate)"
    }
    #endif

    private lazy var nowPlayingArtwork = UIImage(named: "NowPlayingArtwork").map(Self.makeArtwork)
    private let session = AVAudioSession.sharedInstance()
    private var run: AudioRun?
    private var documentOpen: Task<Void, Never>?
    private var preparation: Task<Void, Never>?
    private var preparationID: UUID?
    private var sessionActive = false
    private var interruptionInProgress = false
    private enum Drain {
        case rendering(until: ContinuousClock.Instant)
        case presenting(until: ContinuousClock.Instant, observeUntil: ContinuousClock.Instant)
    }

    private var drain: Drain?
    private var finishing: AudioRun.Result?
    private var playAfterDrain = false
    private var outputIDs = Set<String>()
    private var externalOutputIDs = Set<String>()
    private var timer: Timer?
    private var observers: [NSObjectProtocol] = []
    private var remoteTargets: [(MPRemoteCommand, Any)] = []

    init() {
        watch(AVAudioSession.interruptionNotification, object: session) { model, note in
            model.interruption(note)
        }
        watch(AVAudioSession.routeChangeNotification, object: session) { model, note in
            let reason = note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt
            if reason == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue {
                model.routeDisconnected()
            } else if reason == AVAudioSession.RouteChangeReason.newDeviceAvailable.rawValue,
                      model.state == .playing {
                let previous = note.userInfo?[AVAudioSessionRouteChangePreviousRouteKey] as? AVAudioSessionRouteDescription
                model.rememberReplacement(previous: previous)
            }
        }
        watch(.AVAudioEngineConfigurationChange, object: nil) { model, note in
            guard let changed = note.object as? AVAudioEngine,
                  changed === model.run?.graph?.engine, !changed.isRunning,
                  model.state == .playing, !model.interruptionInProgress else { return }
            if let result = model.run?.sequence.result, result != .active {
                model.suspendOutput()
            } else {
                model.run?.setRunning(false)
                model.run?.closeGraph()
                model.startPlayback(automatic: true)
            }
        }
        watch(AVAudioSession.mediaServicesWereLostNotification, object: session) { model, _ in
            model.mediaServicesChanged()
        }
        watch(AVAudioSession.mediaServicesWereResetNotification, object: session) { model, _ in
            model.mediaServicesChanged()
        }

        let remote = MPRemoteCommandCenter.shared()
        add(remote.playCommand) { $0.play() }
        add(remote.pauseCommand) { $0.pause() }
        publishNowPlaying()
        let timer = Timer(timeInterval: 0.1, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.tick() }
        }
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    deinit {
        timer?.invalidate()
        observers.forEach(NotificationCenter.default.removeObserver)
        for (command, target) in remoteTargets { command.removeTarget(target) }
        preparation?.cancel()
        run = nil
        if sessionActive { try? session.setActive(false, options: .notifyOthersOnDeactivation) }
    }

    func select(_ work: Work) {
        documentOpen?.cancel()
        documentError = nil
        replaceSelection(with: work)
    }

    private func replaceSelection(with work: Work) {
        guard self.work != work else { return }
        stop()
        self.work = work
    }

    var currentPart: Score? {
        work.parts.indices.contains(partIndex) ? work.parts[partIndex] : nil
    }

    func openDocument(_ result: Result<[URL], Error>) {
        guard !openingDocument else {
            documentError = "Another score is still opening. Try opening this file again when it finishes."
            return
        }
        let url: URL
        switch result {
        case .success(let urls):
            guard urls.count == 1, let file = urls.first else {
                documentError = "Open one score at a time."
                return
            }
            url = file
        case .failure(let error):
            documentError = error.localizedDescription
            return
        }
        documentError = nil
        openingDocument = true
        documentOpen = Task { [weak self] in
            let result = await Task.detached(priority: .userInitiated) {
                Result { try LocalScore(url: url) }
            }.value
            guard let self else { return }
            defer {
                self.documentOpen = nil
                self.openingDocument = false
            }
            // Selecting a bundled score cancels the result, not a coordinated read already in progress.
            guard !Task.isCancelled else { return }
            switch result {
            case .success(let local):
                let score = Score(id: UUID().uuidString, title: local.title, local: local)
                self.replaceSelection(with: Work(score))
            case .failure(let error):
                self.documentError = [error.localizedDescription, self.documentError]
                    .compactMap { $0 }.joined(separator: "\n")
            }
        }
    }

    func play() {
        guard state != .playing, !preparing else { return }
        interruptionInProgress = false
        resumeAfterInterruption = false
        if drain != nil {
            playAfterDrain = true
            publishNowPlaying()
        } else {
            startPlayback()
        }
    }

    private var canRecoverOnCurrentOutput: Bool {
        let current = Set(session.currentRoute.outputs.map(\.uid))
        return !outputIDs.isEmpty && !current.isEmpty && externalOutputIDs.isSubset(of: current)
    }

    private func isExternal(_ port: AVAudioSessionPortDescription) -> Bool {
        port.portType != .builtInSpeaker && port.portType != .builtInReceiver
    }

    private func rememberOutput() {
        let outputs = session.currentRoute.outputs
        outputIDs = Set(outputs.map(\.uid))
        externalOutputIDs = Set(outputs.filter(isExternal).map(\.uid))
    }

    private func rememberReplacement(previous: AVAudioSessionRouteDescription?) {
        let outputs = session.currentRoute.outputs
        let prior = previous.map { Set($0.outputs.map(\.uid)) } ?? outputIDs
        let replacement = outputs.allSatisfy(isExternal) && outputs.contains { !prior.contains($0.uid) }
        if canRecoverOnCurrentOutput || replacement { rememberOutput() }
    }

    private func startPlayback(automatic: Bool = false) {
        // Activation can itself change the route. An output that disappeared
        // must not be bypassed by recovery before its notification arrives.
        guard !automatic || canRecoverOnCurrentOutput else { suspendOutput(); return }
        error = nil
        if run == nil {
            if !automatic && !sessionActive && !session.currentRoute.outputs.isEmpty { rememberOutput() }
            prepareRun(automatic: automatic)
            return
        }
        do {
            if !sessionActive {
                try session.setCategory(.playback, mode: .default)
                try session.setActive(true)
                sessionActive = true
            }
            guard !automatic || canRecoverOnCurrentOutput else { suspendOutput(); return }
            rememberOutput()
            #if DEBUG
            run?.probe = probe
            #endif
            run?.setRunning(true)
            try run?.startGraph()
            state = .playing
            activeSounds = run?.sounds
        } catch {
            run?.setRunning(false)
            releaseGraph()
            if state == .playing { state = .paused }
            if state == .stopped { run = nil }
            self.error = error.localizedDescription
        }
        tick()
        publishNowPlaying()
    }

    private func prepareRun(automatic: Bool) {
        guard preparationID == nil else { return }
        let id = UUID()
        let work = self.work
        let disk = soundPackage.disk
        preparationID = id
        preparing = true
        preparation = Task { [weak self] in
            let result: Result<PreparedAudio, Error>
            do { result = .success(try await disk.prepare(work)) }
            catch { result = .failure(error) }
            guard let self, self.preparationID == id else { return }
            self.clearPreparation()
            switch result {
            case .success(let prepared):
                self.run = AudioRun(prepared: prepared)
                self.startPlayback(automatic: automatic)
            case .failure(let error):
                self.error = error.localizedDescription
                if automatic { self.releaseGraph() }
                self.publishNowPlaying()
            }
        }
    }

    private func cancelPreparation() {
        preparation?.cancel()
        clearPreparation()
    }

    private func clearPreparation() {
        preparation = nil
        preparationID = nil
        preparing = false
    }

    func pause() {
        resumeAfterInterruption = false
        playAfterDrain = false
        guard state == .playing else { publishNowPlaying(); return }
        beginDrain()
        state = .paused
        tick()
        publishNowPlaying()
    }

    func stop() {
        resumeAfterInterruption = false
        playAfterDrain = false
        error = nil
        finishing = nil
        let wasPreparing = preparing
        cancelPreparation()
        if wasPreparing { releaseGraph() }
        guard state != .stopped else { publishNowPlaying(); return }
        beginDrain()
        resetPosition()
        if drain == nil { run = nil }
        tick()
        publishNowPlaying()
    }

    private var presentationTime: Duration {
        let graphLatency = run?.graph?.presentationLatency ?? 0
        return .seconds(max(graphLatency, session.outputLatency) + session.ioBufferDuration)
    }

    private func beginDrain() {
        guard drain == nil, run?.graph != nil else { return }
        #if DEBUG
        probe?.armDrain()
        #endif
        run?.setRunning(false)
        // A running graph that has stopped pulling must not hold transport forever.
        drain = .rendering(until: .now + presentationTime + .milliseconds(300))
    }

    private func tick() {
        #if DEBUG
        if let probe {
            let pcm = probe.reading()
            let report = "\(pcm.rate),\(pcm.channels),\(pcm.audibleBlocks),\(pcm.presentedDrain)"
            if outputReport != report { outputReport = report }
        }
        #endif
        if state != .stopped, let run {
            let current = run.elapsed
            if elapsed != current { elapsed = current }
            let sequence = run.sequence
            if partIndex != sequence.part {
                partIndex = sequence.part
                publishNowPlaying()
            }
            if sequence.result != .active, finishing == nil {
                finishing = sequence.result
                beginDrain()
                if drain == nil { finishDrain(); return }
            }
        }
        guard let drain else { return }
        guard run?.graph?.engine.isRunning == true else { finishDrain(); return }
        switch drain {
        case .rendering(let deadline):
            if run?.isQuiet == true {
                // Rust has submitted the fade, but the output can still own it.
                let deadline = ContinuousClock.now + presentationTime
                self.drain = .presenting(until: deadline, observeUntil: deadline + manualProbeAllowance)
            } else if .now >= deadline {
                finishDrain()
            }
        case .presenting(let deadline, let observeUntil):
            guard .now >= deadline else { return }
            if .now < observeUntil, awaitsManualProbe { return }
            finishDrain()
        }
    }

    private var awaitsManualProbe: Bool {
        #if DEBUG
        if finishing == nil, let reading = probe?.reading() {
            return reading.presentedDrain != reading.requestedDrain
        }
        #endif
        return false
    }

    private var manualProbeAllowance: Duration {
        #if DEBUG
        if finishing == nil, let reading = probe?.reading(), reading.rate > 0 {
            // The tap can batch more samples than the hardware buffer. Its
            // first batch can straddle source silence; let it deliver the
            // next one too. The natural ending is measured without this hold.
            return .seconds(2 * Double(reading.blockFrames) / Double(reading.rate))
        }
        #endif
        return .zero
    }

    private func resetPosition() {
        #if DEBUG
        if let probe {
            stoppedAtDrain = probe.reading().presentedDrain
            if let snapshot = run?.sequence {
                stopPosition = "\(snapshot.part)|\(snapshot.elapsed)"
            }
        }
        #endif
        state = .stopped
        elapsed = 0
        partIndex = 0
        activeSounds = nil
    }

    private func settleResult(_ result: AudioRun.Result) {
        resumeAfterInterruption = false
        if result == .unavailable { error = PlayerError.nextPart.localizedDescription }
        resetPosition()
    }

    private func finishDrain() {
        let result = finishing
        finishing = nil
        let play = result != .unavailable && playAfterDrain && canRecoverOnCurrentOutput
        playAfterDrain = false
        releaseGraph(keepSession: play)
        if let result { settleResult(result) }
        if state == .stopped { run = nil }
        else if let run { elapsed = run.elapsed }
        if play { startPlayback(automatic: true) }
        else { publishNowPlaying() }
    }

    private func releaseGraph(keepSession: Bool = false) {
        drain = nil
        run?.closeGraph()
        if sessionActive && !keepSession {
            do {
                try session.setActive(false, options: .notifyOthersOnDeactivation)
                sessionActive = false
            } catch {
                self.error = error.localizedDescription
            }
        }
    }

    private func interruption(_ note: Notification) {
        guard let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt,
              let type = AVAudioSession.InterruptionType(rawValue: raw) else { return }
        switch type {
        case .began:
            if note.userInfo?[AVAudioSessionInterruptionReasonKey] as? UInt ==
                AVAudioSession.InterruptionReason.routeDisconnected.rawValue {
                sessionActive = false
                routeDisconnected()
                return
            }
            guard !interruptionInProgress else { return }
            interruptionInProgress = true
            resumeAfterInterruption = state == .playing || preparing
            sessionActive = false
            suspendOutput()
        case .ended:
            guard interruptionInProgress else { return }
            interruptionInProgress = false
            let options = note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
            let shouldResume = resumeAfterInterruption && state != .playing &&
                AVAudioSession.InterruptionOptions(rawValue: options).contains(.shouldResume)
            resumeAfterInterruption = false
            if shouldResume { startPlayback(automatic: true) }
            else { publishNowPlaying() }
        @unknown default: break
        }
    }

    private func routeDisconnected() {
        resumeAfterInterruption = false
        suspendOutput()
    }

    private func mediaServicesChanged() {
        interruptionInProgress = false
        resumeAfterInterruption = false
        sessionActive = false
        suspendOutput()
    }

    private func suspendOutput() {
        cancelPreparation()
        playAfterDrain = false
        run?.setRunning(false)
        if state == .playing { state = .paused }
        releaseGraph()
        if state != .stopped, let result = run?.sequence.result, result != .active {
            settleResult(result)
        }
        finishing = nil
        if state == .stopped { run = nil }
        tick()
        publishNowPlaying()
    }

    private func watch(_ name: Notification.Name, object: AnyObject?,
                       _ handle: @escaping @MainActor (PlayerModel, Notification) -> Void) {
        let deliver: @MainActor (Notification) -> Void = { [weak self] note in
            if let self { handle(self, note) }
        }
        let token = NotificationCenter.default.addObserver(forName: name, object: object, queue: nil) { note in
            DispatchQueue.main.async { deliver(note) }
        }
        observers.append(token)
    }

    private func add(_ command: MPRemoteCommand, _ action: @escaping @MainActor (PlayerModel) -> Void) {
        let deliver: @MainActor () -> Void = { [weak self] in
            if let self { action(self) }
        }
        let target = command.addTarget { _ in
            DispatchQueue.main.async { deliver() }
            return .success
        }
        remoteTargets.append((command, target))
    }

    private nonisolated static func makeArtwork(_ image: UIImage) -> MPMediaItemArtwork {
        MPMediaItemArtwork(boundsSize: image.size) { size in
            guard size != image.size, size.width.isFinite, size.height.isFinite,
                  size.width > 0, size.height > 0 else { return image }
            let format = UIGraphicsImageRendererFormat()
            format.scale = 1
            format.opaque = true
            return UIGraphicsImageRenderer(size: size, format: format).image { _ in
                image.draw(in: CGRect(origin: .zero, size: size))
            }
        }
    }

    private func publishNowPlaying() {
        let remote = MPRemoteCommandCenter.shared()
        remote.playCommand.isEnabled = state == .paused && !interruptionInProgress
        remote.pauseCommand.isEnabled = state == .playing || resumeAfterInterruption || playAfterDrain
        guard state != .stopped else {
            MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
            return
        }
        let sequence = run?.sequence
        let parts = work.parts
        let index = sequence?.part ?? partIndex
        let part = parts.indices.contains(index) ? parts[index] : nil
        var info: [String: Any] = [
            MPMediaItemPropertyTitle: part?.title ?? work.title,
            MPMediaItemPropertyArtist: TracelineAmbientApp.productName,
            MPNowPlayingInfoPropertyElapsedPlaybackTime: part == nil ? elapsed : sequence?.elapsed ?? 0,
            MPNowPlayingInfoPropertyPlaybackRate: state == .playing ? 1.0 : 0.0,
        ]
        if part != nil {
            info[MPNowPlayingInfoPropertyPlaybackQueueIndex] = index
            info[MPNowPlayingInfoPropertyPlaybackQueueCount] = parts.count
            if work.release == .album { info[MPMediaItemPropertyAlbumTitle] = work.title }
        }
        if let nowPlayingArtwork { info[MPMediaItemPropertyArtwork] = nowPlayingArtwork }
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }
}
