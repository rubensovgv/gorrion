import AppKit
import Testing
@testable import Gorrion
@testable import GorrionCore

@Test @MainActor func laIslaSeRenuevaSinPerderSuContenido() {
    _ = NSApplication.shared
    let hud = ControlHUD(modelo: DemoGorrion(), abrirHistorial: { _ in }, enPantalla: false)
    let viejo = hud.panel, vista = viejo.contentView
    viejo.setFrameOrigin(NSPoint(x: 40, y: 50))
    viejo.collectionBehavior = []
    hud.renovarPanel()
    #expect(hud.panel !== viejo)
    #expect(hud.panel.contentView === vista)
    #expect(hud.panel.frame == viejo.frame)
    #expect(hud.panel.collectionBehavior.isSuperset(of: [.canJoinAllSpaces, .canJoinAllApplications, .fullScreenAuxiliary]))
    #expect(!viejo.isVisible)
}
