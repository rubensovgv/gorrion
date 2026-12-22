import AppKit
import SwiftUI
import Testing
@testable import Gorrion
@testable import GorrionCore

@MainActor private func montar() -> (DemoGorrion, Navegacion, NSWindow) {
    _ = NSApplication.shared
    let modelo = DemoGorrion()
    modelo.settings.sounds = false
    modelo.settings.userName = ""
    modelo.settings.welcomed = false
    let nav = Navegacion()
    nav.saludo = Saludo()
    let v = VentanaDePrueba(contentRect: NSRect(x: -4000, y: -4000, width: 1060, height: 700), styleMask: [.borderless], backing: .buffered, defer: false)
    v.isReleasedWhenClosed = false
    v.contentView = NSHostingView(rootView: Aparato(modelo: modelo, nav: nav))
    v.orderBack(nil)
    return (modelo, nav, v)
}

private final class VentanaDePrueba: NSWindow { override var canBecomeKey: Bool { true } }

@MainActor private func hasta(_ s: Double, _ c: () -> Bool) async -> Bool {
    let fin = Date.now.addingTimeInterval(s)
    while Date.now < fin { if c() { return true }; try? await Task.sleep(for: .milliseconds(50)) }
    return c()
}

@Test @MainActor func bienvenidaDePrincipioAFin() async throws {
    let (modelo, nav, v) = montar()
    defer { v.close() }
    try await Task.sleep(for: .milliseconds(600))
    #expect(!(v.firstResponder is NSTextView))
    nav.saludo?.inicio = .now
    #expect(await hasta(9) { v.firstResponder is NSTextView })
    let campo = try #require(v.firstResponder as? NSTextView)
    campo.insertText("  Ana   María ", replacementRange: campo.selectedRange())
    try await Task.sleep(for: .milliseconds(300))
    #expect(!modelo.settings.welcomed)
    campo.insertNewline(nil)
    #expect(await hasta(3) { modelo.settings.welcomed })
    #expect(modelo.settings.userName == "Ana María")
    #expect(nav.saludo?.salida != nil)
    #expect(await hasta(8) { nav.saludo == nil && nav.vuelo == nil })
}

@Test @MainActor func bienvenidaCerradaAMediasVuelveAEmpezar() async throws {
    let (modelo, nav, v) = montar()
    defer { v.close() }
    nav.saludo?.inicio = .now
    #expect(await hasta(9) { v.firstResponder is NSTextView })
    nav.saludo = Saludo()
    #expect(await hasta(3) { !(v.firstResponder is NSTextView) })
    #expect(!modelo.settings.welcomed)
    nav.saludo?.inicio = .now
    #expect(await hasta(9) { v.firstResponder is NSTextView })
    (v.firstResponder as? NSTextView)?.insertNewline(nil)
    #expect(await hasta(3) { modelo.settings.welcomed })
    #expect(modelo.settings.userName == "")
}

@Test @MainActor func bienvenidaSeSaltaConElTecladoYRespetaLaPagina() async throws {
    let (modelo, nav, v) = montar()
    defer { v.close() }
    nav.pagina = .historial
    nav.saludo?.inicio = .now
    try await Task.sleep(for: .milliseconds(500))
    let intro = try #require(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: v.windowNumber, context: nil,
                                              characters: "\r", charactersIgnoringModifiers: "\r", isARepeat: false, keyCode: 36))
    #expect(v.performKeyEquivalent(with: intro))
    #expect(await hasta(1.5) { v.firstResponder is NSTextView })
    #expect(!modelo.settings.welcomed)
    (v.firstResponder as? NSTextView)?.insertNewline(nil)
    #expect(await hasta(3) { modelo.settings.welcomed })
    #expect(nav.pagina == .historial)
}

@Test @MainActor func bienvenidaSinTerminarNoVuelveSiYaSeHaDictado() throws {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: dir) }
    let nuevo = try LiveGorrion(directory: dir)
    Saludo.darPorVistaSiYaSeUso(nuevo)
    #expect(!nuevo.settings.welcomed)
    nuevo.history = [HistoryEntry(id: UUID(), createdAt: .now, duration: 1, text: "uno dos tres", engine: nil, status: .done, errorMessage: nil, appName: nil, processingTime: nil, hasAudio: false)]
    nuevo.saveHistory()
    nuevo.shutdown()
    let otra = try LiveGorrion(directory: dir)
    #expect(!otra.settings.welcomed)
    Saludo.darPorVistaSiYaSeUso(otra)
    otra.shutdown()
    #expect(try LiveGorrion(directory: dir).settings.welcomed)
}

@Test @MainActor func clicEnLaCabezaSoloHacePiar() async throws {
    let (modelo, nav, v) = montar()
    defer { v.close() }
    nav.saludo = nil
    nav.pagina = .historial
    modelo.startOrStop()
    #expect(await hasta(2) { modelo.phase != .idle })
    try await Task.sleep(for: .milliseconds(300))
    for _ in 0..<2 {
        for tipo in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            v.sendEvent(try #require(NSEvent.mouseEvent(with: tipo, location: NSPoint(x: 46, y: 700 - 72), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: v.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)))
        }
    }
    #expect(await hasta(1) { nav.pios == 2 })
    #expect(nav.saludo == nil && nav.vuelo == nil && nav.pagina == .historial)

    let contenido = try #require(v.contentView), cabeza = NSRect(x: 20, y: contenido.isFlipped ? 40 : 600, width: 60, height: 60)
    var gestos = Set<Data>()
    let fin = Date.now.addingTimeInterval(0.7)
    while Date.now < fin {
        let r = try #require(contenido.bitmapImageRepForCachingDisplay(in: cabeza))
        contenido.cacheDisplay(in: cabeza, to: r)
        gestos.insert(try #require(r.representation(using: .png, properties: [:])))
        try await Task.sleep(for: .milliseconds(12))
    }
    #expect(gestos.count >= 3)
    if let dir = ProcessInfo.processInfo.environment["GORRION_FOTOS"] {
        for (i, g) in gestos.enumerated() { try g.write(to: URL(fileURLWithPath: dir).appendingPathComponent("pio-\(i).png")) }
    }
}
