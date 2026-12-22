import Foundation

struct ElevenLabs: Client {
  let provider = APIProvider.elevenLabs
  let endpoint = "https://api.elevenlabs.io/v1/speech-to-text"
  let validation = "https://api.elevenlabs.io/v1/user"
  func authorize(_ r: inout URLRequest, _ key: String) {
    r.setValue(key, forHTTPHeaderField: "xi-api-key")
  }
  func request(_ c: Clip) -> URLRequest {
    let words = c.words.filter {
      $0.count <= 50 && $0.split(whereSeparator: { $0.isWhitespace }).count <= 5
        && $0.rangeOfCharacter(from: CharacterSet(charactersIn: "<>{}[]\\")) == nil
    }
    return multipart(
      c,
      [
        ("model_id", "scribe_v3"), ("language_code", c.language), ("tag_audio_events", "false"),
        ("diarize", "false"), ("timestamps_granularity", "none"),
      ] + words.prefix(100).map { ("keyterms", $0) })
  }
}
