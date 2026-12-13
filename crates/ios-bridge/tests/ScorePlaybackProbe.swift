import Foundation
import TracelineScoreBridge

// TRA-155 native adapter: import the packaged module with the Swift owner.
@main struct ScorePlaybackProbe {
    static func main() throws {
        let args = CommandLine.arguments
        precondition(args.count == 3)
        let text = try String(contentsOfFile: args[1], encoding: .utf8)
        let companion = try String(contentsOfFile: args[2], encoding: .utf8)
        precondition(TracelineScore.abiVersion == TA_SCORE_ABI_VERSION)
        let discovered = try TracelineScore.companionName(in: text)
        precondition(discovered == "shared.txt")
        let standaloneURL = URL(fileURLWithPath: args[1]).deletingLastPathComponent()
            .appendingPathComponent("courtyard.txt")
        let standalone = try String(contentsOf: standaloneURL, encoding: .utf8)
        let none = try TracelineScore.companionName(in: standalone)
        precondition(none == nil)
        do {
            _ = try TracelineScore(text)
            preconditionFailure("missing companion was accepted")
        } catch let error as TracelineScoreError {
            precondition(error.status == TA_SCORE_TEXT_ERROR && error.line == 5)
            precondition(error.message.contains("shared.txt"))
        }
        let oversized = String(repeating: "#", count: Int(TA_SCORE_V1_MAX_UTF8_BYTES) + 1)
        func expectOversize(
            _ score: String, _ companion: (name: String, text: String)?, line: UInt32
        ) throws {
            do {
                _ = try TracelineScore(score, companion: companion)
                preconditionFailure("oversized input was accepted")
            } catch let error as TracelineScoreError {
                precondition(error.status == TA_SCORE_TEXT_ERROR && error.line == line)
                precondition(error.message.contains("1 MiB"))
            }
        }
        try expectOversize(oversized, nil, line: 0)
        try expectOversize(text, ("shared.txt", oversized), line: 5)
        do {
            _ = try TracelineScore(text, companion: ("unrequested.txt", oversized))
            preconditionFailure("missing companion was accepted")
        } catch let error as TracelineScoreError {
            precondition(error.status == TA_SCORE_TEXT_ERROR && error.line == 5)
            precondition(error.message.contains("supply the companion text for « shared.txt »"))
        }
        func prepare() throws -> TracelineScoreRenderer {
            let score = try TracelineScore(text, companion: (discovered!, companion))
            return try score.prepare(rateHz: 48000, seed: 0xfe87_6543_2109_abcd)
        }
        let frames: UInt32 = 2048
        var pcm = [Float](repeating: .nan, count: Int(frames) * 2)
        var owner: TracelineScoreRenderer? = try prepare()
        weak let retired = owner
        owner!.withUnsafeNativeHandle { handle in
            pcm.withUnsafeMutableBufferPointer { output in
                precondition(score_callback_stop_and_drain(handle, output.baseAddress, frames) == TA_SCORE_OK)
            }
            precondition(ta_score_v1_frames(handle) == UInt64(frames))
        }
        owner = nil
        precondition(retired == nil)
        precondition(pcm.allSatisfy(\.isFinite) && pcm.contains { $0 != 0 })
        print("Swift score: discovered companion; diagnostics and oversized inputs checked; native callback rendered \(frames) frames; joined before releasing owner")
    }
}
