import Foundation

final class FileStream: NSObject, URLSessionDataDelegate, @unchecked Sendable {
  private let handle: FileHandle
  private let expected: Int64
  private var offset: Int64
  private let output: AsyncThrowingStream<Int64, Error>.Continuation
  init(
    _ handle: FileHandle, _ size: Int64, _ offset: Int64,
    _ output: AsyncThrowingStream<Int64, Error>.Continuation
  ) {
    self.handle = handle
    expected = size
    self.offset = offset
    self.output = output
  }
  func urlSession(
    _ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
    completionHandler: @escaping @Sendable (URLSession.ResponseDisposition) -> Void
  ) {
    guard let http = response as? HTTPURLResponse,
      http.statusCode == 200
        || (http.statusCode == 206
          && http.value(forHTTPHeaderField: "Content-Range")?.hasPrefix("bytes \(offset)-") == true)
    else {
      output.finish(throwing: Failure(t("Falló la descarga", "Download failed")))
      completionHandler(.cancel)
      return
    }
    if http.statusCode == 200 {
      do {
        try handle.truncate(atOffset: 0)
        offset = 0
      } catch {
        output.finish(throwing: error)
        completionHandler(.cancel)
        return
      }
    }
    completionHandler(.allow)
  }
  func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
    do {
      guard offset + Int64(data.count) <= expected else {
        throw Failure(t("Tamaño incorrecto", "Wrong file size"))
      }
      try handle.write(contentsOf: data)
      offset += Int64(data.count)
      output.yield(offset)
    } catch {
      output.finish(throwing: error)
      dataTask.cancel()
    }
  }
  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    do { try handle.close() } catch {
      output.finish(throwing: error)
      return
    }
    if let error {
      output.finish(throwing: error)
    } else if offset != expected {
      output.finish(throwing: Failure(t("Descarga incompleta", "Incomplete download")))
    } else {
      output.finish()
    }
  }
  static func download(_ session: URLSession, _ asset: Asset, _ file: URL) throws
    -> AsyncThrowingStream<Int64, Error>
  {
    let handle = try FileHandle(forWritingTo: file)
    let n = Int64(try handle.seekToEnd())
    var req = URLRequest(
      url: URL(string: asset.url)!, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 60)
    req.setValue("bytes=\(n)-", forHTTPHeaderField: "Range")
    return AsyncThrowingStream(bufferingPolicy: .bufferingNewest(1)) { out in
      let delegate = FileStream(handle, asset.bytes, n, out)
      let transfer = URLSession(
        configuration: session.configuration, delegate: delegate, delegateQueue: nil)
      let task = transfer.dataTask(with: req)
      out.onTermination = { _ in transfer.invalidateAndCancel() }
      task.resume()
    }
  }
}
