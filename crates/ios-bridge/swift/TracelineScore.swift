import TracelineScoreBridge

public struct TracelineScoreError: Error {
    public let status: Int32
    public let line: UInt32
    public let message: String
}

private func checkedHandle(
    _ construct: (UnsafeMutablePointer<OpaquePointer?>, UnsafeMutablePointer<UInt32>,
                  UnsafeMutableBufferPointer<UInt8>) -> Int32
) throws -> OpaquePointer {
    var handle: OpaquePointer?
    var line: UInt32 = 0
    var storage = [UInt8](repeating: 0, count: 1024)
    let status = storage.withUnsafeMutableBufferPointer { construct(&handle, &line, $0) }
    guard status == TA_SCORE_OK, let handle else {
        throw TracelineScoreError(status: status, line: line,
                                  message: String(decoding: storage.prefix { $0 != 0 }, as: UTF8.self))
    }
    return handle
}

private func withScoreUTF8<Result>(
    _ text: String, _ body: (UnsafePointer<UInt8>?, Int) throws -> Result
) rethrows -> Result {
    let limit = Int(TA_SCORE_V1_MAX_UTF8_BYTES)
    // Keep an actual readable range even when C will reject its length.
    let bounded = Array(text.utf8.prefix(limit + 1))
    return try bounded.withUnsafeBufferPointer { try body($0.baseAddress, $0.count) }
}

/// Prepare on a serialized control thread. This owner does not open files.
public final class TracelineScore {
    public enum Placement {
        case stereo, binaural
    }

    public static var abiVersion: UInt32 { ta_score_abi_version() }
    /// Discover an untrusted name without validating notation or opening files.
    /// Resolve it only within the score's authorized document context.
    public static func companionName(in text: String) throws -> String? {
        try withScoreUTF8(text) { input, count in
            var length = 0
            func check(_ status: Int32) throws {
                guard status == TA_SCORE_OK else {
                    throw TracelineScoreError(status: status, line: 0,
                                              message: "Supply a score of at most 1 MiB in UTF-8")
                }
            }
            try check(ta_score_v1_companion_name(input, count, nil, 0, &length))
            guard length != 0 else { return nil }
            var name = [UInt8](repeating: 0, count: length)
            try name.withUnsafeMutableBufferPointer {
                try check(ta_score_v1_companion_name(input, count, $0.baseAddress, $0.count, &length))
            }
            return String(decoding: name, as: UTF8.self)
        }
    }

    private let handle: OpaquePointer

    public init(_ text: String, companion: (name: String, text: String)? = nil) throws {
        if let companion, companion.name.isEmpty {
            throw TracelineScoreError(status: TA_SCORE_INVALID, line: 0,
                                      message: "Supply a nonempty companion name")
        }
        handle = try checkedHandle { out, line, diagnostic in
            withScoreUTF8(text) { input, inputCount in
                withScoreUTF8(companion?.name ?? "") { name, nameCount in
                    withScoreUTF8(companion?.text ?? "") { shared, sharedCount in
                        ta_score_v1_parse(input, inputCount, name, nameCount, shared, sharedCount,
                                          out, line, diagnostic.baseAddress, diagnostic.count)
                    }
                }
            }
        }
    }

    deinit { ta_score_v1_destroy(handle) }

    public func prepare(rateHz: UInt32, seed: UInt64, placement: Placement = .stereo) throws
        -> TracelineScoreRenderer {
        let spatial = UInt32(placement == .stereo ? TA_SCORE_STEREO : TA_SCORE_BINAURAL)
        let renderer = try checkedHandle { out, line, diagnostic in
            ta_score_v1_prepare(handle, rateHz, seed, spatial, out, line,
                             diagnostic.baseAddress, diagnostic.count)
        }
        return TracelineScoreRenderer(renderer)
    }
}

/// Retain the owner on control, not on the audio thread.
public final class TracelineScoreRenderer {
    private let handle: OpaquePointer

    fileprivate init(_ handle: OpaquePointer) { self.handle = handle }
    deinit { ta_score_v1_renderer_destroy(handle) }

    /// Lend the handle to a native callback for a scoped stream run.
    /// Stop and drain the stream before returning, including on errors.
    /// Do not retain or use the handle beyond this scope.
    /// Only one caller can render or query the handle at a time.
    public func withUnsafeNativeHandle<Result>(_ body: (OpaquePointer) throws -> Result) rethrows -> Result {
        try withExtendedLifetime(self) { try body(handle) }
    }
}
