import Foundation
import Observation
import Synchronization
import Testing
@testable import Gorrion
@testable import GorrionCore

@MainActor private func panel() -> (DemoGorrion, ControlHUD) {
    let m = DemoGorrion()
    m.settings.sounds = false
    m.phase = .idle
    return (m, ControlHUD(modelo: m, abrirHistorial: { _ in }, enPantalla: false))
}

private func respira() async throws { try await Task.sleep(for: .milliseconds(150)) }

@Test @MainActor func falloMientrasGrabasSeVeAlTerminar() async throws {
    let (m, c) = panel()
    let fallo = Notice.failed(entryID: UUID(), message: "x", api: .groqTurbo)
    m.phase = .recording(since: .now, mode: .toggle); try await respira()
    m.notice = fallo; try await respira()
    #expect(c.estado.aviso == nil)
    m.phase = .transcribing(since: .now, engine: .whisperTurbo); try await respira()
    #expect(c.estado.aviso == nil)
    let bien = Notice.delivered(words: 3, pasted: true, fallback: nil, incomplete: false)
    m.phase = .idle; m.notice = bien; try await respira()
    #expect(c.estado.aviso == bien)
    try await Task.sleep(for: .seconds(1.5))
    #expect(c.estado.aviso == fallo)
    #expect(c.pendientes.isEmpty)
}

@Test @MainActor func entregaNormalMientrasGrabasNoSeAcumula() async throws {
    let (m, c) = panel()
    m.phase = .recording(since: .now, mode: .toggle); try await respira()
    m.notice = .delivered(words: 3, pasted: true, fallback: nil, incomplete: false); try await respira()
    m.phase = .idle; try await respira()
    #expect(c.estado.aviso == nil)
}

@Test @MainActor func avisoSinSenalSoloMientrasEscucha() async throws {
    let (m, c) = panel()
    m.phase = .starting; try await respira()
    let salio = Atomic(false)
    // El medidor de demostración simula voz y retira el aviso enseguida: se comprueba que llegó a salir.
    withObservationTracking { _ = c.estado.sinSenal } onChange: { salio.store(true, ordering: .relaxed) }
    m.notice = .noMicrophoneSignal; try await respira()
    let visto = salio.load(ordering: .relaxed)
    #expect(visto)
    m.phase = .idle; try await respira()
    #expect(!c.estado.sinSenal)
    #expect(c.pendientes.isEmpty)
}

@Test @MainActor func sinVozMientrasGrabasTambienSeAvisa() async throws {
    let (m, c) = panel()
    m.phase = .recording(since: .now, mode: .toggle); try await respira()
    m.notice = .noSpeech; try await respira()
    m.phase = .idle; try await respira()
    #expect(c.estado.aviso == .noSpeech)
}

@Test @MainActor func copiadoAtrasadoNoMandaPegar() async throws {
    let (m, c) = panel()
    let a = Notice.delivered(words: 9, pasted: false, fallback: nil, incomplete: false)
    m.phase = .transcribing(since: .now, engine: .whisperTurbo); try await respira()
    m.notice = a; try await respira()
    m.phase = .idle; m.notice = .delivered(words: 3, pasted: true, fallback: nil, incomplete: false); try await respira()
    #expect(!c.estado.atrasado)
    try await Task.sleep(for: .seconds(1.5))
    #expect(c.estado.aviso == a)
    #expect(c.estado.atrasado)
}

@Test @MainActor func soloSaleElUltimoResultadoNormal() async throws {
    let (m, c) = panel()
    func bien(_ n: Int) -> Notice { .delivered(words: n, pasted: true, fallback: nil, incomplete: false) }
    m.phase = .transcribing(since: .now, engine: .whisperTurbo); try await respira()
    m.notice = bien(100); try await respira()
    m.notice = bien(200); try await respira()
    m.phase = .idle; m.notice = bien(300); try await respira()
    #expect(c.estado.aviso == bien(300))
    #expect(c.pendientes.isEmpty)
}

@Test @MainActor func unFalloCortadoVuelveASalir() async throws {
    let (m, c) = panel()
    let fallo = Notice.failed(entryID: UUID(), message: "x")
    m.notice = fallo; try await respira()
    m.notice = nil
    m.phase = .recording(since: .now, mode: .toggle); try await respira()
    #expect(c.estado.aviso == nil)
    m.phase = .idle; try await respira()
    #expect(c.estado.aviso == fallo)
}

@Test @MainActor func unFalloCortadoVuelveConLaAppReal() async throws {
    let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: carpeta) }
    let m = try LiveGorrion(directory: carpeta)
    m.settings.sounds = false
    let c = ControlHUD(modelo: m, abrirHistorial: { _ in }, enPantalla: false)
    let fallo = Notice.failed(entryID: UUID(), message: "x")
    m.notice = fallo; try await respira()
    m.notice = nil; try await respira()
    #expect(c.estado.aviso == fallo)
    m.phase = .starting; try await respira()
    #expect(c.estado.aviso == nil)
    m.phase = .idle; try await respira()
    #expect(c.estado.aviso == fallo)
}

@Test @MainActor func unAvisoMenorNoTapaUnFalloReciente() async throws {
    let (m, c) = panel()
    let fallo = Notice.failed(entryID: UUID(), message: "x")
    m.notice = fallo; try await respira()
    m.notice = .addedToDictionary(term: "Hola"); try await respira()
    #expect(c.estado.aviso == .addedToDictionary(term: "Hola"))
    #expect(c.pendientes == [fallo])
}
