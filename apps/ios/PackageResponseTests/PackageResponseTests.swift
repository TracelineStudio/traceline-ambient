import Foundation
import XCTest
@testable import TracelineAmbient

final class PackageResponseTests: XCTestCase {
    func testReplySizeBoundsStagingBeforeAndAfterConversion() async throws {
        guard let origin = ProcessInfo.processInfo.environment["PACKAGE_FIXTURE_URL"] else {
            throw XCTSkip("Set PACKAGE_FIXTURE_URL to the loopback HTTPS fixture")
        }
        let release = try XCTUnwrap(SoundPackageRelease.current)
        for path in ["no-length", "oversized-length", "overlong-body"] {
            let url = try XCTUnwrap(URL(string: origin)).appending(path: path)
            let asset = SoundPackageRelease.Asset(url: url, bytes: release.soundfont.bytes,
                                                   sha256: release.soundfont.sha256)
            let stage = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
            defer { try? FileManager.default.removeItem(at: stage) }
            let (events, continuation) = AsyncStream.makeStream(of: SoundPackageDownload.Event.self)
            let delegate = SoundPackageDownload(asset: asset, stage: stage) { event in
                continuation.yield(event)
                if case .complete = event { continuation.finish() }
            }
            let session = SoundPackageDownload.session(delegate: delegate)
            defer { session.invalidateAndCancel() }
            var request = URLRequest(url: asset.url)
            request.setValue("identity", forHTTPHeaderField: "Accept-Encoding")
            let completed = expectation(description: "Transfer finishes: \(path)")
            let measure = Task {
                var peak: Int64?
                var result: Result<URL, Error>?
                for await event in events {
                    switch event {
                    case .progress(let bytes): peak = max(peak ?? 0, bytes)
                    case .complete(let completion): result = completion
                    }
                }
                completed.fulfill()
                return (peak, result)
            }
            session.dataTask(with: request).resume()
            await fulfillment(of: [completed], timeout: 30)
            measure.cancel()
            let (peak, result) = await measure.value
            let size = try? stage.resourceValues(forKeys: [.fileSizeKey]).fileSize
            if path == "overlong-body" {
                let written = try XCTUnwrap(peak, "The exact declared length must convert")
                XCTAssertLessThanOrEqual(written, asset.bytes)
                if case .success? = result {
                    XCTAssertEqual(size.map(Int64.init), asset.bytes)
                } else {
                    XCTAssertNotNil(result)
                    XCTAssertNil(size)
                }
            } else {
                XCTAssertNil(peak, "An unbounded response must not convert: \(path)")
                XCTAssertNil(size)
                guard case .failure(let error)? = result, let error = error as? SoundPackageError,
                      case .size = error else {
                    XCTFail("Expected rejection by the length gate: \(path)")
                    continue
                }
            }
            print("\(path): converted=\(peak != nil), peak reported bytes=\(peak ?? 0), staged bytes=\(size ?? 0)")
        }
    }
}
