import Foundation
import Synchronization
import Testing

@testable import GorrionCore

final class Mock: URLProtocol, @unchecked Sendable {
  static let response = Mutex((code: 200, body: "", calls: 0))
  override class func canInit(with request: URLRequest) -> Bool { true }
  override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
  override func startLoading() {
    let (code, body, _) = Self.response.withLock {
      $0.calls += 1
      return $0
    }
    if code == 0 {
      client?.urlProtocol(self, didFailWithError: URLError(.notConnectedToInternet))
      return
    }
    client?.urlProtocol(
      self,
      didReceive: HTTPURLResponse(
        url: request.url!, statusCode: code, httpVersion: nil, headerFields: nil)!,
      cacheStoragePolicy: .notAllowed)
    client?.urlProtocol(self, didLoad: Data(body.utf8))
    client?.urlProtocolDidFinishLoading(self)
  }
  override func stopLoading() {}
}
@Test func providers() async throws {
  let config = URLSessionConfiguration.ephemeral
  config.protocolClasses = [Mock.self]
  let session = URLSession(configuration: config)
  let audio = (0..<16000).map { Float(sin(Double($0) / 12) * 0.25) }
  let terms = [DictionaryTerm(term: "Papelink", uses: 10)]
  for (id, model, field) in [
    (EngineID.groqTurbo, "whisper-large-v3-turbo", "prompt"),
    (.groqLarge, "whisper-large-v3", "prompt"), (.openAI, "gpt-transcribe", "keywords[]"),
    (.elevenLabs, "scribe_v3", "keyterms"), (.deepgram, "nova-3", "keyterm"),
    (.gemini, "gemini-transcribe-1", "custom_vocabulary"),
    (.mistral, "voxtral-mini-transcribe-3-1", "context_bias"),
  ] {
    let api = try #require(id.provider?.client)
    let r = try api.request(.init(data: Data("fLaC".utf8), id: id, language: "es", terms: terms))
    let body = (r.url?.absoluteString ?? "") + String(decoding: r.httpBody ?? Data(), as: UTF8.self)
    #expect(r.httpMethod == "POST")
    for piece in [field, model, "Papelink", "es"] { #expect(body.contains(piece)) }
    if id == .gemini {
      #expect(body.contains("verbatim"))
      #expect(!body.contains("smart"))
    }
    if id == .elevenLabs {
      #expect(body.contains("timestamps_granularity"))
      #expect(body.contains("none"))
    }
    let value =
      switch id {
      case .deepgram: #"{"results":{"channels":[{"alternatives":[{"transcript":"Hola"}]}]}}"#
      case .gemini:
        #"{"status":"completed","steps":[{"type":"model_output","content":[{"text":"Hola"}]}]}"#
      default: #"{"text":"Hola"}"#
      }
    for code in [200, 401, 402, 429, 503, 0] {
      Mock.response.withLock { $0 = (code, value, 0) }
      do {
        let result = try await api.run(
          audio, id: id, language: "es", terms: terms, key: "test", client: session)
        #expect(code == 200)
        #expect(result == "Hola")
      } catch {
        #expect(code != 200)
        #expect(error.localizedDescription.contains(api.provider.name))
      }
      let calls = Mock.response.withLock { $0.calls }
      #expect(calls == (code == 503 ? 2 : 1))
    }
  }
  let c = Catalog(
    root: FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString))
  let pipeline = Pipeline(catalog: c, client: session, getKey: { _ in "test" })
  let silence = try await pipeline.run(
    [Float](repeating: 0, count: 64000), .groqTurbo, AppSettings(), [])
  #expect(silence.text.isEmpty)
  if let dir = ProcessInfo.processInfo.environment["GORRION_TEST_MODELS"] {
    let p = Pipeline(
      catalog: Catalog(root: URL(fileURLWithPath: dir)), client: session, getKey: { _ in "test" })
    for code in [0, 429] {
      Mock.response.withLock { $0 = (code, "{}", 0) }
      let result = try await p.transcribe(
        URL(fileURLWithPath: dir).deletingLastPathComponent().appendingPathComponent("short.aiff"),
        settings: AppSettings(), terms: [])
      #expect(result.engine == .whisperTurbo)
      #expect(result.text.contains("primavera"))
      let calls = Mock.response.withLock { $0.calls }
      #expect(calls == 1)
    }
    await p.local.clear()
  } else {
    print("Integración con Whisper sin ejecutar. Falta GORRION_TEST_MODELS.")
  }
}
