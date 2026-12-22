import Foundation

struct Gemini: Client {
  let provider = APIProvider.gemini
  let endpoint = "https://generativelanguage.googleapis.com/v1beta/interactions"
  let validation = "https://generativelanguage.googleapis.com/v1beta/models"
  let seconds = 360
  func authorize(_ r: inout URLRequest, _ key: String) {
    r.setValue(key, forHTTPHeaderField: "x-goog-api-key")
  }
  func request(_ c: Clip) throws -> URLRequest {
    var r = URLRequest(url: URL(string: endpoint)!)
    r.httpMethod = "POST"
    r.setValue("application/json", forHTTPHeaderField: "Content-Type")
    let config: [String: Any] = [
      "mode": ["type": "verbatim"], "language_codes": c.language.map { [$0] } ?? [],
      "custom_vocabulary": Array(c.words.prefix(1000)),
    ]
    r.httpBody = try JSONSerialization.data(withJSONObject: [
      "model": "gemini-transcribe-1", "store": false,
      "input": [
        ["type": "audio", "mime_type": "audio/flac", "data": c.data.base64EncodedString()]
      ], "generation_config": ["transcription_config": config],
    ])
    return r
  }
  func parse(_ data: Data) throws -> String {
    struct Result: Decodable {
      struct Step: Decodable {
        struct Item: Decodable { let text: String? }
        let type: String, content: [Item]?
      }
      let status: String, steps: [Step]
    }
    let result = try JSONDecoder().decode(Result.self, from: data)
    let parts = result.steps.filter { $0.type == "model_output" }.flatMap { $0.content ?? [] }
      .compactMap(\.text)
    guard result.status == "completed", !parts.isEmpty else {
      throw issue(t("Respuesta incompleta", "Incomplete response"))
    }
    return parts.joined(separator: " ")
  }
}
