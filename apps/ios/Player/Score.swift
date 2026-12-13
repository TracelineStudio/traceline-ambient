import Foundation
import TracelinePlayerBridge

struct Score: Equatable, Identifiable, Sendable {
    let id: String
    let title: String
    let local: LocalScore?

    init(id: String, title: String, local: LocalScore? = nil) {
        self.id = id
        self.title = title
        self.local = local
    }

    static func == (lhs: Self, rhs: Self) -> Bool { lhs.id == rhs.id }

    static let attic = Self(id: "attic", title: "Attic")
    static let bundled = [
        attic,
        Self(id: "blazing-rides-1", title: "Blazing Rides I: the oath"),
        Self(id: "blazing-rides-2", title: "Blazing Rides II: the riders"),
        Self(id: "blazing-rides-3", title: "Blazing Rides III: the return"),
        Self(id: "blazing-rides-4", title: "Blazing Rides IV: the ascent"),
        Self(id: "braid", title: "Braid"),
        Self(id: "chapel", title: "Chapel"),
        Self(id: "cloister", title: "Cloister"),
        Self(id: "daemon-eleison", title: "Daemon Eleison"),
        Self(id: "distance", title: "Distance"),
        Self(id: "drift", title: "Drift"),
        Self(id: "foundry", title: "Foundry"),
        Self(id: "four-hours", title: "Four hours"),
        Self(id: "halo", title: "Halo"),
        Self(id: "infinitary-piano-fixed-loop", title: "Infinitary piano: fixed loop"),
        Self(id: "infinitary-piano-generative-loop", title: "Infinitary piano: generative loop"),
        Self(id: "lantern", title: "Lantern"),
        Self(id: "mirage", title: "Mirage"),
        Self(id: "nebula-1", title: "Nebula"),
        Self(id: "nebula-2", title: "Nebula II"),
        Self(id: "nebula-3", title: "Nebula III"),
        Self(id: "nebula-4", title: "Nebula IV"),
        Self(id: "nebula-5", title: "Nebula V"),
        Self(id: "nebula-6", title: "Nebula VI"),
        Self(id: "nebula-7", title: "Nebula VII"),
        Self(id: "nebula-8", title: "Nebula VIII"),
        Self(id: "nebula-run", title: "Nebula, the run"),
        Self(id: "shapes", title: "Shapes"),
        Self(id: "shore", title: "Shore"),
        Self(id: "solstice-1", title: "Solstice"),
        Self(id: "solstice-2", title: "Solstice, part two: the lion"),
        Self(id: "solstice-3", title: "Solstice, finale"),
        Self(id: "swell", title: "Swell"),
        Self(id: "tide", title: "Tide"),
    ]

    static let filenameExtensions = ["tlscore", "tlambient", "txt"]

    func url() throws -> URL {
        for suffix in Self.filenameExtensions {
            if let url = Bundle.main.url(forResource: id, withExtension: suffix, subdirectory: "pieces") { return url }
        }
        throw PlayerError.missingScore
    }
}

// The handle is immutable; an opened player clones the playlist before returning.
final class BundledPlaylist: @unchecked Sendable {
    let handle: OpaquePointer
    let parts: [Score]

    init(file: String, scores: [String: Score]) throws {
        guard let url = Bundle.main.url(forResource: file, withExtension: "txt", subdirectory: "playlists"),
              let opened = url.withUnsafeFileSystemRepresentation({ ta_player_v1_playlist_open($0) }) else {
            throw PlayerError.missingPlaylist
        }
        do {
            let folder = url.deletingLastPathComponent()
            parts = try (0..<ta_player_v1_playlist_count(opened)).map { index in
                guard let path = ta_player_v1_playlist_part_path(opened, index),
                      let relative = String(validatingUTF8: path),
                      let score = scores[folder.appendingPathComponent(relative).standardizedFileURL.path] else {
                    throw PlayerError.missingScore
                }
                return score
            }
        } catch {
            ta_player_v1_playlist_destroy(opened)
            throw error
        }
        handle = opened
    }

    deinit { ta_player_v1_playlist_destroy(handle) }
}

struct Work: Identifiable, Equatable, Sendable {
    enum Release { case album, piece }
    enum Source { case score(Score), playlist(BundledPlaylist) }

    let id: String
    let title: String
    let release: Release
    let source: Source

    init(_ score: Score) {
        id = score.id
        title = score.title
        release = .piece
        source = .score(score)
    }

    init(id: String, title: String, release: Release, playlist: BundledPlaylist) {
        self.id = id
        self.title = title
        self.release = release
        source = .playlist(playlist)
    }

    var parts: [Score] {
        if case .playlist(let playlist) = source { return playlist.parts }
        return []
    }

    static func == (left: Work, right: Work) -> Bool { left.id == right.id }
}

struct Library {
    let albums: [Work]
    let pieces: [Work]
    let unavailable: [String]

    init() {
        var paths: [String: Score] = [:]
        for score in Score.bundled {
            if let url = try? score.url() { paths[url.standardizedFileURL.path] = score }
        }
        let releases: [(id: String, title: String, release: Work.Release)] = [
            ("nebula", "Nebula", .album),
            ("solstice", "Solstice", .album),
            ("blazing-rides", "Blazing Rides", .piece),
        ]
        var works: [Work] = []
        var missing: [String] = []
        for release in releases {
            do {
                let playlist = try BundledPlaylist(file: release.id, scores: paths)
                works.append(Work(id: release.id, title: release.title, release: release.release, playlist: playlist))
            } catch {
                missing.append(release.title)
            }
        }
        let grouped = Set(works.flatMap(\.parts).map(\.id))
        albums = works.filter { $0.release == .album }
        pieces = (works.filter { $0.release == .piece } + Score.bundled.filter { !grouped.contains($0.id) }.map(Work.init))
            .sorted { $0.title.localizedStandardCompare($1.title) == .orderedAscending }
        unavailable = missing
    }

    func work(id: String) -> Work? { albums.first { $0.id == id } ?? pieces.first { $0.id == id } }
}

enum PlayerError: LocalizedError {
    case missingScore, missingPlaylist, prepare, nextPart, output

    var errorDescription: String? {
        switch self {
        case .missingScore: "The bundled score is missing."
        case .missingPlaylist: "The bundled playlist could not be read."
        case .prepare: "The selected work could not be prepared."
        case .nextPart: "The next part was not ready. Playback stopped."
        case .output: "No audio output is available."
        }
    }
}
