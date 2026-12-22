import Foundation
import Testing
@testable import Gorrion
@testable import GorrionCore

@Test @MainActor func volumenDelSonido() throws {
    #expect(AppSettings().soundVolume == 0.5)
    #expect(Sonido.ganancia(0.5) == 0.25)
    #expect(Sonido.ganancia(0.1) < 0.02)
    #expect(Sonido.ganancia(4) == 1)
    #expect(VolumenLCD.valor(en: -20) == 0.1)
    #expect(VolumenLCD.valor(en: 1) == 0.1)
    #expect(VolumenLCD.valor(en: 40) == 0.5)
    #expect(VolumenLCD.valor(en: 500) == 1)
}

@Test func ajustesAntiguosConservanTodoAlAnadirElVolumen() throws {
    var previo = AppSettings()
    previo.sounds = false
    previo.historyLimit = 50
    previo.engine = .whisperTurbo
    var campos = try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode(previo)) as? [String: Any])
    campos["soundVolume"] = nil
    campos["soundName"] = nil
    let nuevo = try JSONDecoder().decode(AppSettings.self, from: Store.migrate(JSONSerialization.data(withJSONObject: campos)))
    #expect(nuevo == previo)
}

@Test @MainActor func cadaTimbreTieneSusDosSonidos() throws {
    #expect(Timbre.allCases.count == 8)
    #expect(Timbre.de(AppSettings().soundName) == .gorrion)
    #expect(Timbre.de("otro") == .gorrion)
    for timbre in Timbre.allCases {
        for momento in [Sonido.Momento.inicio, .fin] {
            let url = try #require(Sonido.archivo(timbre, momento))
            #expect(try Data(contentsOf: url).count > 4000)
        }
    }
}

@Test @MainActor func nombreDelSaludo() throws {
    #expect(Nombre.limpio("  Ana \n María  ") == "Ana María")
    #expect(Nombre.limpio(String(repeating: "a", count: 90)).count == Nombre.maximo)
    #expect(!Nombre.saludo("").contains(","))
    #expect(Nombre.saludo("Ana").hasSuffix(", Ana"))
    #expect(!AppSettings().welcomed)
    for n in ["bienvenida", "entrada", "piar"] { #expect(try Data(contentsOf: #require(Sintonia.archivo(n))).count > 8000) }
}
