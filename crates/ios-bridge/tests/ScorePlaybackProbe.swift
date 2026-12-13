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
        do {
            _ = try TracelineScore(text)
            preconditionFailure("missing companion was accepted")
        } catch let error as TracelineScoreError {
            precondition(error.status == TA_SCORE_TEXT_ERROR && error.line == 5)
            precondition(error.message.contains("shared.txt"))
        }
        func prepare() throws -> TracelineScoreRenderer {
            let score = try TracelineScore(text, companion: ("shared.txt", companion))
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
        print("Swift score: diagnostic at line 5; native callback rendered \(frames) frames; joined before releasing owner")
    }
}
