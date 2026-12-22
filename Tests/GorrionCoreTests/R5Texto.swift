import Foundation
import Testing

@testable import GorrionCore

@Test func ronda5Bucles() {
  for t in ["Voy a comprar una casa en la playa.", "Voy a comprar pan en la tienda nueva."] {
    #expect(
      Voice.doubtful("Tengo un plan para hoy. " + String(repeating: t + " ", count: 3), voice: 8))
  }
  for t in ["uno", "2024"] {
    let n = String(repeating: t + " ", count: 20)
    #expect(Voice.doubtful(n, voice: 8))
    #expect(Voice.collapsed(n) == n)
  }
  for t in ["1234 0000 0000 0000 0000", "cero cero cero cero siete"] {
    #expect(!Voice.doubtful(t, voice: 1))
  }
}

@Test func secuenciasNumericas() {
  for text in [
    String(repeating: "1 2 3 4 5 ", count: 12),
    String(repeating: "uno ", count: 30) + "y ahora seguimos",
  ] {
    #expect(Voice.doubtful(text, voice: 8))
    #expect(Voice.collapsed(text) == text)
  }
  let decimal = String(repeating: "punto cero ", count: 4) + "punto uno"
  #expect(Voice.collapsed(decimal) == decimal)
}
