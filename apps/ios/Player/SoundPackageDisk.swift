import CryptoKit
import Foundation
import TracelinePlayerBridge

struct SoundPackageRelease: Decodable, Sendable {
    struct Asset: Decodable, Sendable {
        let url: URL
        let bytes: Int64
        let sha256: String
    }

    let version: String
    let soundfont: Asset

    static let current: Self? = {
        guard let url = Bundle.main.url(forResource: "soundfont-v0.1.0", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let release = try? JSONDecoder().decode(Self.self, from: data),
              release.soundfont.bytes > 0,
              release.soundfont.sha256.count == 64,
              release.soundfont.sha256.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }),
              release.soundfont.url.isPackageHTTPS(host: "github.com") else { return nil }
        return release
    }()
}

extension URL {
    func isPackageHTTPS(host name: String) -> Bool {
        scheme == "https" && host == name && (port == nil || port == 443) && user == nil && password == nil
    }
}

enum SoundPackageError: LocalizedError {
    case wifi, response, size, digest, unreadable, space, storage

    var errorDescription: String? {
        switch self {
        case .wifi: "Connect to Wi-Fi, then try again."
        case .response: "The server did not send the sound package over HTTPS."
        case .size: "The download did not match the listed size."
        case .digest: "The download did not match the published sound package."
        case .unreadable: "The downloaded sound package could not be opened."
        case .space: "There isn’t enough room for the sound package. Free some space and try again."
        case .storage: "The sound package could not be saved or removed."
        }
    }

    static func message(for error: Error) -> String {
        if let failure = error as? SoundPackageError { return failure.localizedDescription }
        let failure = error as NSError
        if noSpace(failure) { return Self.space.localizedDescription }
        if failure.domain == NSCocoaErrorDomain || failure.domain == NSPOSIXErrorDomain ||
            (failure.domain == NSURLErrorDomain && failure.code == NSURLErrorCannotWriteToFile) {
            return Self.storage.localizedDescription
        }
        return "The sound package could not be downloaded. Try again on Wi-Fi."
    }

    private static func noSpace(_ error: NSError) -> Bool {
        if (error.domain == NSPOSIXErrorDomain && error.code == Int(ENOSPC)) ||
            (error.domain == NSCocoaErrorDomain && error.code == NSFileWriteOutOfSpaceError) { return true }
        return (error.userInfo[NSUnderlyingErrorKey] as? NSError).map(noSpace) ?? false
    }
}

actor SoundPackageDisk {
    enum Status { case absent, installed, unusable }
    struct ValidatedStage: Sendable { fileprivate let file: URL }

    private let release: SoundPackageRelease?
    private var folder: URL?
    private var checkedAbandonedFiles = false
    private let files = FileManager.default

    init(release: SoundPackageRelease?) { self.release = release }

    private func storage() throws -> URL {
        if let folder { return folder }
        let support = try files.url(for: .applicationSupportDirectory, in: .userDomainMask,
                                    appropriateFor: nil, create: true)
        var folder = support.appending(path: "SoundPackage", directoryHint: .isDirectory)
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try folder.setResourceValues(values)
        self.folder = folder
        return folder
    }

    private func cleanAbandonedFiles() throws {
        guard !checkedAbandonedFiles else { return }
        for item in try files.contentsOfDirectory(at: storage(), includingPropertiesForKeys: nil)
            where item.pathExtension == "partial" {
            try files.removeItem(at: item)
        }
        checkedAbandonedFiles = true
    }

    private func installedFile() throws -> URL {
        try storage().appending(path: "traceline-ambient.sf2")
    }

    func status() -> Status {
        // A cleanup error must not hide a usable install. Before accepting a
        // download, stagingFile requires this cleanup to succeed.
        try? cleanAbandonedFiles()
        guard let release, let url = try? installedFile(), files.fileExists(atPath: url.path) else {
            return .absent
        }
        do {
            try verifyBytes(at: url, asset: release.soundfont)
            return .installed
        } catch { return .unusable }
    }

    func stagingFile(for id: UUID) throws -> URL {
        guard let release else { throw SoundPackageError.storage }
        try cleanAbandonedFiles()
        let folder = try storage()
        let capacity = try folder.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
            .volumeAvailableCapacityForImportantUsage
        if let capacity, capacity < release.soundfont.bytes { throw SoundPackageError.space }
        return folder.appending(path: id.uuidString + ".partial")
    }

    func validate(_ stage: URL) throws -> ValidatedStage {
        guard let release else { throw SoundPackageError.storage }
        try verifyBytes(at: stage, asset: release.soundfont)
        try Task.checkCancellation()
        guard stage.withUnsafeFileSystemRepresentation({ ta_player_v1_soundfont_readable($0) }) else {
            throw SoundPackageError.unreadable
        }
        return ValidatedStage(file: stage)
    }

    func install(_ stage: ValidatedStage) throws {
        let destination = try installedFile()
        // Both files are on the same volume. A failed rename leaves the last
        // verified install in place, including when a retry runs out of space.
        try stage.file.withUnsafeFileSystemRepresentation { source in
            try destination.withUnsafeFileSystemRepresentation { target in
                guard let source, let target else { throw SoundPackageError.storage }
                guard rename(source, target) == 0 else {
                    throw NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
                }
            }
        }
    }

    func discard(_ stage: URL) {
        do { try files.removeItem(at: stage) }
        catch let error as CocoaError where error.code == .fileNoSuchFile { return }
        catch { checkedAbandonedFiles = false }
    }

    func remove() throws {
        let url = try installedFile()
        do { try files.removeItem(at: url) }
        catch let error as CocoaError where error.code == .fileNoSuchFile { return }
    }

    func prepare(_ work: Work) throws -> PreparedAudio {
        try Task.checkCancellation()
        guard let release, let url = try? installedFile(), files.fileExists(atPath: url.path) else {
            return try PreparedAudio(work: work)
        }
        do {
            try verifyBytes(at: url, asset: release.soundfont)
            try Task.checkCancellation()
            return try PreparedAudio(work: work, verifiedBank: url, version: release.version)
        } catch is CancellationError {
            throw CancellationError()
        } catch {
            return try PreparedAudio(work: work, packageUnavailable: true)
        }
    }

    private func verifyBytes(at url: URL, asset: SoundPackageRelease.Asset) throws {
        let values = try url.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey])
        guard values.isRegularFile == true, values.fileSize.map(Int64.init) == asset.bytes else {
            throw SoundPackageError.size
        }
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        var hash = SHA256()
        var bytes: Int64 = 0
        while let chunk = try file.read(upToCount: 1 << 20), !chunk.isEmpty {
            try Task.checkCancellation()
            bytes += Int64(chunk.count)
            guard bytes <= asset.bytes else { throw SoundPackageError.size }
            hash.update(data: chunk)
        }
        guard bytes == asset.bytes else { throw SoundPackageError.size }
        let digest = hash.finalize().map { String(format: "%02x", $0) }.joined()
        guard digest == asset.sha256 else { throw SoundPackageError.digest }
    }
}
