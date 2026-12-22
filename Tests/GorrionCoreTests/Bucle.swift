import Testing

@testable import GorrionCore

@Test func bucles() {
  let frase = "Es un poco más lento, pero sigue siendo más rápido que las otras dos. "
  let distinta = "Es un poco más rápido que las otras."
  #expect(Voice.looping(String(repeating: frase, count: 8) + distinta, seconds: 5.3))
  #expect(Voice.looping(String(repeating: frase, count: 8) + distinta, seconds: 60))
  #expect(!Voice.looping(frase + distinta, seconds: 7))
  #expect(!Voice.looping("Sí", seconds: 0.4))
  #expect(!Voice.looping("no no no no no no", seconds: 2))
}
