import AVFAudio
import TracelinePlayerBridge

// Preparation hands the unopened graph a single owning handle. It can move
// to the control thread, but only that thread can attach it to a render graph.
final class PreparedAudio: @unchecked Sendable {
    enum Sounds: Equatable {
        case builtIn, package(String), packageUnavailable
    }

    static let rate: UInt32 = 48_000
    let player: OpaquePointer
    let sounds: Sounds

    init(work: Work, verifiedBank: URL? = nil, version: String = "",
         packageUnavailable: Bool = false) throws {
        let handle: OpaquePointer?
        switch work.source {
        case .score(let score):
            if let local = score.local {
                if let verifiedBank {
                    handle = verifiedBank.withUnsafeFileSystemRepresentation {
                        ta_player_v1_from_score_with_bank(local.handle, Self.rate, 1, Self.rate / 200, $0)
                    }
                } else {
                    handle = ta_player_v1_from_score(local.handle, Self.rate, 1, Self.rate / 200)
                }
            } else {
                let url = try score.url()
                handle = url.withUnsafeFileSystemRepresentation { path in
                    if let verifiedBank {
                        return verifiedBank.withUnsafeFileSystemRepresentation {
                            ta_player_v1_open_with_bank(path, Self.rate, 1, Self.rate / 200, $0)
                        }
                    }
                    return ta_player_v1_open(path, Self.rate, 1, Self.rate / 200)
                }
            }
        case .playlist(let playlist):
            if let verifiedBank {
                handle = verifiedBank.withUnsafeFileSystemRepresentation {
                    ta_player_v1_open_playlist_with_bank(playlist.handle, Self.rate, 1, Self.rate / 200, $0)
                }
            } else {
                handle = ta_player_v1_open_playlist(playlist.handle, Self.rate, 1, Self.rate / 200)
            }
        }
        guard let handle else { throw PlayerError.prepare }
        player = handle
        if ta_player_v1_uses_bank(handle) { sounds = .package(version) }
        else { sounds = packageUnavailable ? .packageUnavailable : .builtIn }
    }

    deinit {
        // AudioRun closes the graph before releasing this handle. Dropping
        // sample buffers then needs neither the main nor the render thread.
        let address = UInt(bitPattern: player)
        DispatchQueue.global(qos: .utility).async { ta_player_v1_destroy(OpaquePointer(bitPattern: address)) }
    }
}

final class AudioRun {
    static let rate = PreparedAudio.rate
    private let prepared: PreparedAudio
    private var player: OpaquePointer { prepared.player }
    var sounds: PreparedAudio.Sounds { prepared.sounds }
    private(set) var graph: Graph?
    #if DEBUG
    var probe: TAMixerProbe?
    #endif

    init(prepared: PreparedAudio) { self.prepared = prepared }

    deinit { graph?.close() }

    var elapsed: TimeInterval { Double(ta_player_v1_frames(player)) / Double(Self.rate) }
    enum Result: UInt32 { case active, ended, unavailable }
    var sequence: (part: Int, result: Result, elapsed: TimeInterval) {
        let state = ta_player_v1_sequence_state(player)
        return (Int(state.part), Result(rawValue: state.status) ?? .unavailable,
                Double(state.part_frames) / Double(Self.rate))
    }

    var isQuiet: Bool { ta_player_v1_is_quiet(player) }

    func setRunning(_ running: Bool) { ta_player_v1_set_running(player, running) }

    func startGraph() throws {
        if graph == nil {
            let graph = try Graph(player: player)
            #if DEBUG
            if let probe { graph.installProbe(probe) }
            #endif
            self.graph = graph
        }
        if let graph, !graph.engine.isRunning { try graph.engine.start() }
    }

    func closeGraph() {
        graph?.close()
        graph = nil
    }

    final class Graph {
        let engine = AVAudioEngine()
        private let source: TAAudioSource
        var presentationLatency: TimeInterval { source.node.outputPresentationLatency }

        #if DEBUG
        private var hasProbe = false

        func installProbe(_ probe: TAMixerProbe) {
            source.observeDrains(with: probe)
            probe.observe(engine.mainMixerNode)
            hasProbe = true
        }
        #endif

        init(player: OpaquePointer) throws {
            let output = engine.outputNode.outputFormat(forBus: 0)
            guard output.channelCount > 0, output.sampleRate > 0,
                  let format = AVAudioFormat(commonFormat: .pcmFormatFloat32,
                                             sampleRate: Double(AudioRun.rate),
                                             channels: 2, interleaved: false) else {
                throw PlayerError.output
            }
            source = TAAudioSource(player: player, format: format)
            engine.attach(source.node)
            // Keep the score clock independent of route rate and channel layout.
            engine.connect(source.node, to: engine.mainMixerNode, format: format)
            engine.prepare()
        }

        func close() {
            source.retire()
            engine.stop()
            #if DEBUG
            if hasProbe { engine.mainMixerNode.removeTap(onBus: 0) }
            #endif
            engine.detach(source.node)
        }
    }
}
