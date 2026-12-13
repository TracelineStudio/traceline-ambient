import Foundation

final class SoundPackageDownload: NSObject, URLSessionDataDelegate, URLSessionDownloadDelegate {
    enum Event {
        case progress(Int64)
        case complete(Result<URL, Error>)
    }

    private let gate: SoundPackageRelease.Asset
    private let stage: URL
    private let send: @Sendable (Event) -> Void
    // URLSession delivers these callbacks on its serial delegate queue.
    private var outcome: Result<URL, Error>?
    private var percent: Int64 = -1

    init(asset: SoundPackageRelease.Asset, stage: URL, send: @escaping @Sendable (Event) -> Void) {
        gate = asset
        self.stage = stage
        self.send = send
    }

    static func session(delegate: SoundPackageDownload) -> URLSession {
        let config = URLSessionConfiguration.ephemeral
        config.allowsCellularAccess = false
        config.waitsForConnectivity = false
        config.httpShouldSetCookies = false
        config.urlCredentialStorage = nil
        config.urlCache = nil
        return URLSession(configuration: config, delegate: delegate, delegateQueue: nil)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
                    completionHandler: @escaping (URLRequest?) -> Void) {
        guard request.url?.isPackageHTTPS(host: "release-assets.githubusercontent.com") == true else {
            outcome = .failure(SoundPackageError.response)
            completionHandler(nil)
            task.cancel()
            return
        }
        var redirect = request
        redirect.setValue("identity", forHTTPHeaderField: "Accept-Encoding")
        completionHandler(redirect)
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask,
                    didReceive response: URLResponse,
                    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        do {
            // A download delegate first sees progress after a write. Admit
            // only a bounded response before URLSession opens its temp file.
            try check(response)
            completionHandler(.becomeDownload)
        } catch {
            outcome = .failure(error)
            completionHandler(.cancel)
        }
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask,
                    didBecome downloadTask: URLSessionDownloadTask) {
        send(.progress(0))
    }

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask,
                    didWriteData bytesWritten: Int64, totalBytesWritten: Int64,
                    totalBytesExpectedToWrite: Int64) {
        guard outcome == nil else { return }
        do {
            try check(downloadTask.response)
            guard totalBytesExpectedToWrite == gate.bytes, totalBytesWritten <= gate.bytes else {
                throw SoundPackageError.size
            }
            let next = totalBytesWritten * 100 / gate.bytes
            if next != percent {
                percent = next
                send(.progress(totalBytesWritten))
            }
        } catch {
            outcome = .failure(error)
            downloadTask.cancel()
        }
    }

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask,
                    didFinishDownloadingTo location: URL) {
        guard outcome == nil else { return }
        do {
            try check(downloadTask.response)
            let size = try location.resourceValues(forKeys: [.fileSizeKey]).fileSize
            guard size.map(Int64.init) == gate.bytes else { throw SoundPackageError.size }
            // The session owns this URL and removes it when the callback returns.
            try FileManager.default.moveItem(at: location, to: stage)
            outcome = .success(stage)
        } catch { outcome = .failure(error) }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        let result: Result<URL, Error>
        switch (error, outcome) {
        case (_, .failure(let failure)): result = .failure(failure)
        case (let error?, _): result = .failure(error)
        case (nil, .success(let url)): result = .success(url)
        case (nil, nil): result = .failure(SoundPackageError.response)
        }
        send(.complete(result))
        session.finishTasksAndInvalidate()
    }

    private func check(_ response: URLResponse?) throws {
        guard let response = response as? HTTPURLResponse, response.statusCode == 200,
              let url = response.url, url.scheme == "https",
              url.isPackageHTTPS(host: "release-assets.githubusercontent.com") || url == gate.url,
              (response.value(forHTTPHeaderField: "Content-Encoding")?.lowercased() ?? "identity") == "identity"
        else { throw SoundPackageError.response }
        guard response.expectedContentLength == gate.bytes else { throw SoundPackageError.size }
    }
}