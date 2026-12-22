import Foundation

struct OpenAI: Client {
  let provider = APIProvider.openAI
  let endpoint = "https://api.openai.com/v1/audio/transcriptions"
  let validation = "https://api.openai.com/v1/models"
  func request(_ c: Clip) -> URLRequest {
    multipart(
      c,
      [("model", "gpt-transcribe"), ("languages[]", c.language)]
        + c.words.prefix(100).map { ("keywords[]", $0) })
  }
}
