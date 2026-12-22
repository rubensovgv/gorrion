import CryptoKit
import Foundation
import Synchronization
import Testing

@testable import GorrionCore

final class FilesMock: URLProtocol, @unchecked Sendable {
  override class func canInit(with request: URLRequest) -> Bool { true }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func startLoading() {
    let n = Int(request.value(forHTTPHeaderField: "Range")!.dropFirst(6).split(separator: "-")[0])!
    client?.urlProtocol(
      self,
      didReceive: HTTPURLResponse(
        url: request.url!, statusCode: 206, httpVersion: nil,
        headerFields: ["Content-Range": "bytes \(n)-99999/100000"])!,
      cacheStoragePolicy: .notAllowed)
    client?.urlProtocol(self, didLoad: Data(repeating: 1, count: 100000 - n))
    client?.urlProtocolDidFinishLoading(self)
  }
  override func stopLoading() {}
}
@Test func download() async throws {
  let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
  defer { try? FileManager.default.removeItem(at: root) }
  let config = URLSessionConfiguration.ephemeral
  config.protocolClasses = [FilesMock.self]
  let hash = SHA256.hash(data: Data(repeating: 1, count: 100000)).map { String(format: "%02x", $0) }
    .joined()
  let c = Catalog(
    root: root, session: URLSession(configuration: config),
    assets: (1...3).map {
      Asset(name: "file\($0)", bytes: 100000, hash: hash, url: "https://example.invalid/\($0)")
    })
  let dir = c.folder(.parakeetV3).appendingPathExtension("partial")
  try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
  try Data(repeating: 1, count: 75000).write(to: dir.appendingPathComponent("file1"))
  let states = Mutex([ModelState]())
  try await c.install(.parakeetV3) { state in states.withLock { $0.append(state) } }
  let sequence = states.withLock { $0 }
  let values = sequence.compactMap {
    if case .downloading(let n) = $0 { return n }
    return nil
  }
  #expect(values.first == 0.25)
  #expect(values.last == 1)
  #expect(values == values.sorted())
  #expect(sequence.filter { $0 == .verifying }.count <= 1)
}
