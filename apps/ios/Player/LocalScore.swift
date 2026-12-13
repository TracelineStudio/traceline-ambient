import Foundation
import TracelinePlayerBridge

// The Rust score is immutable. Each playback run takes its own copy, and
// Swift retains this owner through every call that borrows the handle.
final class LocalScore: @unchecked Sendable {
    private static let maximumBytes = 1_048_576

    let handle: OpaquePointer
    let title: String

    init(url: URL) throws {
        guard url.isFileURL, Score.filenameExtensions.contains(url.pathExtension.lowercased()) else {
            throw OpenError.message("Choose a .tlscore, .tlambient or score .txt file.")
        }
        let text = try Self.read(url)
        var diagnostic: UnsafeMutablePointer<CChar>?
        let parsed = text.withUnsafeBytes { bytes in
            ta_player_v1_parse_score(bytes.bindMemory(to: UInt8.self).baseAddress, bytes.count, &diagnostic)
        }
        defer { if let diagnostic { ta_player_v1_score_error_free(diagnostic) } }
        guard let parsed else {
            let detail = diagnostic.map { String(cString: $0) } ?? "The score could not be read."
            throw OpenError.message(detail)
        }
        handle = parsed
        let parsedTitle = String(cString: ta_player_v1_score_title(parsed))
        title = parsedTitle.isEmpty ? url.deletingPathExtension().lastPathComponent : parsedTitle
    }

    deinit { ta_player_v1_score_destroy(handle) }

    private static func read(_ url: URL) throws -> Data {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }

        var coordinationError: NSError?
        var read: Result<Data, Error>?
        NSFileCoordinator().coordinate(readingItemAt: url, options: [], error: &coordinationError) { location in
            read = Result {
                let file = try FileHandle(forReadingFrom: location)
                defer { try? file.close() }
                var text = Data()
                // A provider's file size can be missing or stale. Read at most one byte past the limit.
                while let chunk = try file.read(upToCount: min(65_536, maximumBytes + 1 - text.count)),
                      !chunk.isEmpty {
                    guard chunk.count <= maximumBytes - text.count else {
                        throw OpenError.message("This score is too large. Choose a score no larger than 1 MiB (1,048,576 bytes).")
                    }
                    text.append(chunk)
                }
                return text
            }
        }
        if let coordinationError { throw coordinationError }
        guard let read else { throw OpenError.message("The score file could not be read.") }
        return try read.get()
    }

    private enum OpenError: LocalizedError {
        case message(String)

        var errorDescription: String? {
            switch self { case .message(let text): text }
        }
    }
}
