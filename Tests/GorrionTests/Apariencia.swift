import AppKit
import SwiftUI
import Testing
@testable import Gorrion
@testable import GorrionCore

private let ligeras = EstiloIsla.allCases.filter { $0 != .consola }

@MainActor private func isla(_ e: EstiloIsla) -> (DemoGorrion, ControlHUD) {
    _ = NSApplication.shared
    let m = DemoGorrion()
    m.settings.sounds = false
    m.settings.hudStyle = e.rawValue
    return (m, ControlHUD(modelo: m, abrirHistorial: { _ in }, enPantalla: false))
}

@MainActor private func hasta(_ c: () -> Bool) async -> Bool {
    for _ in 0..<60 { if c() { return true }; try? await Task.sleep(for: .milliseconds(50)) }
    return c()
}

@Test func valoresDesconocidosVuelvenAlDeSiempre() {
    #expect(EstiloIsla.de("x") == .consola)
    #expect(Acento.de("x") == .naranja)
    #expect(EstiloIsla.de(AppSettings().hudStyle) == .consola)
    #expect(Acento.de(AppSettings().accent) == .naranja)
    #expect(!AppSettings().darkBird)
}

@Test(arguments: Acento.allCases) func elTextoSeLeeSobreCadaColor(_ a: Acento) {
    func luz(_ c: CGFloat) -> Double { c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4) }
    let c = a.nsColor
    let l = 0.2126 * luz(c.redComponent) + 0.7152 * luz(c.greenComponent) + 0.0722 * luz(c.blueComponent)
    #expect((l + 0.05) / (luz(0.05) + 0.05) >= 4.5)
}

@Test @MainActor func elColorSigueAlAjuste() async {
    let m = DemoGorrion()
    Acento.seguir(m)
    m.settings.accent = "azul"
    #expect(await hasta { Acento.actual == .azul })
    m.settings.accent = "verde"
    #expect(await hasta { Acento.actual == .verde })
    m.settings.accent = "naranja"
    #expect(await hasta { Acento.actual == .naranja })
}

@Test(arguments: ligeras) @MainActor func loImportanteSiempreSaleEscrito(_ e: EstiloIsla) {
    let m = DemoGorrion(), estado = EstadoHUD()
    m.settings.hudStyle = e.rawValue
    let v = VistaHUD(modelo: m, estado: estado)
    let escritos: [Notice] = [
        .failed(entryID: UUID(), message: "x"), .failed(entryID: nil, message: "x"), .cancelled(entryID: UUID()), .noSpeech, .noMicrophoneSignal, .nothingSelected,
        .addedToDictionary(term: "x"), .alreadyInDictionary(term: "x"),
        .delivered(words: 3, pasted: false, fallback: nil, incomplete: false), .delivered(words: 3, pasted: true, fallback: .groqTurbo, incomplete: false),
        .delivered(words: 3, pasted: true, fallback: nil, incomplete: true),
    ]
    for a in escritos { estado.aviso = a; #expect(v.pideTexto, "\(a)") }
    estado.aviso = .delivered(words: 3, pasted: true, fallback: nil, incomplete: false)
    #expect(!v.pideTexto)
    estado.aviso = nil
    m.phase = .recording(since: .now, mode: .toggle); #expect(!v.pideTexto)
    estado.sinSenal = true; #expect(v.pideTexto); estado.sinSenal = false
    m.phase = .transcribing(since: .now, engine: .groqTurbo); #expect(!v.pideTexto)
    m.rescue = .limit; #expect(v.pideTexto)
    m.rescue = .failed; #expect(v.pideTexto)
}

@Test(arguments: EstiloIsla.allCases) @MainActor func elPanelTomaLaMedidaSinMoverseDeSitio(_ e: EstiloIsla) async {
    let (m, c) = isla(e)
    c.panel.setFrameOrigin(NSPoint(x: -3000, y: -3000)); c.panel.orderBack(nil)
    defer { c.panel.close() }
    let y = c.panel.frame.minY, x = c.panel.frame.midX
    m.phase = .recording(since: .now, mode: .toggle)
    #expect(await hasta { abs(c.panel.frame.height - e.alto) < 1 })
    let graba = c.panel.frame
    c.estado.encima = true
    if e != .consola { #expect(await hasta { c.panel.frame.width > graba.width + 40 }) }
    #expect(c.panel.frame.contains(graba.insetBy(dx: 1, dy: 1)))
    #expect(abs(c.panel.frame.minY - y) < 1 && abs(c.panel.frame.midX - x) <= 1.5)
    #expect(c.panel.hasShadow == !e.suelta)
}

@Test(arguments: ligeras) @MainActor func conElRatonEncimaSeCancelaYSeTermina(_ e: EstiloIsla) async throws {
    for termina in [false, true] {
        let (m, c) = isla(e)
        c.panel.setFrameOrigin(NSPoint(x: -3000, y: -3000)); c.panel.orderBack(nil)
        m.phase = .recording(since: .now, mode: .toggle)
        #expect(await hasta { abs(c.panel.frame.height - e.alto) < 1 })
        let ancho = c.panel.frame.width
        c.estado.encima = true
        #expect(await hasta { c.panel.frame.width > ancho + 40 })
        try await Task.sleep(for: .milliseconds(100))
        let t = c.panel.frame.size
        for tipo in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            c.panel.sendEvent(NSEvent.mouseEvent(with: tipo, location: NSPoint(x: termina ? t.width - 17 : 17, y: t.height / 2), modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                                                 windowNumber: c.panel.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!)
        }
        #expect(await hasta { if case .recording = m.phase { false } else { true } })
        if termina { if case .transcribing = m.phase {} else { Issue.record("no transcribe") } } else { #expect(m.phase == .idle) }
        c.panel.close()
    }
}

@Test @MainActor func verEnPantallaTerminaSoloYCedeAlDictado() async {
    _ = NSApplication.shared
    let m = DemoGorrion(), e = EnsayoIsla()
    e.ver(m, quieto: true, visible: false)
    #expect(e.panel?.canBecomeKey == false)
    #expect((e.panel?.level.rawValue ?? 99) < PanelHUD.nuevo().level.rawValue)
    if case .graba = e.pulso {} else { Issue.record("no empieza grabando") }
    try? await Task.sleep(for: .seconds(5))
    #expect(await hasta { e.panel == nil && e.pulso == nil })
    #expect(m.phase == .idle)
}

@Test @MainActor func laMuestraCedeAlDictadoYALosAvisos() async {
    _ = NSApplication.shared
    let m = DemoGorrion(), e = EnsayoIsla()
    e.ver(m, quieto: true, visible: false); #expect(e.panel != nil)
    m.phase = .recording(since: .now, mode: .toggle)
    #expect(await hasta { e.panel == nil })
    e.ver(m, quieto: true, visible: false); #expect(e.panel == nil)
    m.phase = .idle
    e.ver(m, quieto: true, visible: false); #expect(e.panel != nil)
    m.notice = .failed(entryID: UUID(), message: "x")
    #expect(await hasta { e.panel == nil })
    e.ver(m, quieto: true, visible: false); #expect(e.panel == nil)
    m.notice = nil
    e.ver(m, quieto: true, visible: false); e.ver(m, quieto: true, visible: false); #expect(e.panel != nil)
    e.parar()
}

@Test @MainActor func laIslaCreceSinSalirseDeLaPantalla() {
    let v = NSRect(x: -200, y: 40, width: 1000, height: 700)
    for x: CGFloat in [-260, -200, 100, 700, 780] {
        let f = PanelHUD.dentro(NSRect(x: x, y: 90, width: 280, height: 34), de: v)
        #expect(f.minX >= v.minX && f.maxX <= v.maxX && f.minY == 90 && f.width == 280)
    }
    #expect(PanelHUD.dentro(NSRect(x: 100, y: 90, width: 280, height: 34), de: v).minX == 100)
}
