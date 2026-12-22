import Foundation

struct Mistral: Client {
  let provider = APIProvider.mistral
  let endpoint = "https://api.mistral.ai/v1/audio/transcriptions"
  let validation = "https://api.mistral.ai/v1/models"
  func request(_ c: Clip) -> URLRequest {
    multipart(
      c,
      [("model", "voxtral-mini-transcribe-3-1"), ("language", c.language), ("diarize", "false")]
        + c.words.prefix(100).map { ("context_bias", $0) })
  }
}
