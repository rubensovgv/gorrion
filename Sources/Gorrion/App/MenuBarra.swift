import AppKit
import GorrionCore

@MainActor
final class MenuBarra: NSObject, NSMenuDelegate {
    private let modelo: any GorrionModel
    private let abrir: (Pagina?) -> Void
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private var ultimoIcono: (Bool, Acento)?

    init(modelo: any GorrionModel, abrir: @escaping (Pagina?) -> Void) {
        self.modelo = modelo
        self.abrir = abrir
        super.init()
        let m = NSMenu()
        m.delegate = self
        m.autoenablesItems = false
        item.menu = m
        pintar()
        observar()
    }

    private func observar() {
        withObservationTracking { _ = modelo.phase; _ = Acento.actual } onChange: { [weak self] in
            Task { @MainActor in self?.pintar(); self?.observar() }
        }
    }

    private func pintar() {
        let grabando = if case .recording = modelo.phase { true } else { false }
        let acento = Acento.actual
        if let ultimoIcono, ultimoIcono.0 == grabando, ultimoIcono.1 == acento { return }
        ultimoIcono = (grabando, acento)
        let base = Recursos.iconoBarra()
        let img = NSImage(size: base.size)
        img.lockFocus()
        let r = NSRect(origin: .zero, size: base.size)
        base.draw(in: r)
        if grabando { acento.nsColor.set(); r.fill(using: .sourceAtop) }
        img.unlockFocus()
        img.isTemplate = !grabando
        img.accessibilityDescription = grabando ? t("Gorrión grabando", "Gorrión recording") : "Gorrión"
        item.button?.image = img
    }

    func menuNeedsUpdate(_ m: NSMenu) {
        m.removeAllItems()
        let grabando = if case .recording = modelo.phase { true } else { false }
        poner(m, grabando ? t("Terminar", "Finish") : t("Grabar", "Record"), atajo: modelo.shortcuts[.toggle]) { [modelo] in modelo.startOrStop() }
        if grabando { poner(m, t("Cancelar", "Cancel")) { [modelo] in modelo.cancel() } }
        m.addItem(.separator())

        let conTexto = modelo.history.filter { !$0.text.isEmpty }
        if let u = conTexto.first {
            let vista = NSMenuItem(title: recorte(u.text, 46), action: nil, keyEquivalent: ""); vista.isEnabled = false; m.addItem(vista)
        }
        poner(m, t("Copiar la última", "Copy last"), activo: !conTexto.isEmpty) { [modelo] in modelo.copyLast() }
        poner(m, t("Pegar la última", "Paste last"), activo: !conTexto.isEmpty, atajo: modelo.shortcuts[.pasteLast]) { [modelo] in modelo.pasteLast() }
        if conTexto.count > 1 {
            let i = NSMenuItem(title: t("Copiar otra", "Copy another"), action: nil, keyEquivalent: ""); let s = NSMenu(); s.autoenablesItems = false
            for e in conTexto.dropFirst().prefix(8) {
                poner(s, "\(Formato.hora(e.createdAt))  \(recorte(e.text, 44))") { [modelo] in modelo.copy(e.id) }
            }
            i.submenu = s; m.addItem(i)
        }
        m.addItem(.separator())

        let i = NSMenuItem(title: t("Transcribir con", "Transcribe with"), action: nil, keyEquivalent: ""); let s = NSMenu(); s.autoenablesItems = false
        for e in EngineID.allCases where modelo.sirve(e) {
            poner(s, Formato.motor(e), marcado: modelo.settings.engine == e) { [modelo] in modelo.elegir(e) }
        }
        i.submenu = s; i.isEnabled = !s.items.isEmpty; m.addItem(i)
        m.addItem(.separator())
        poner(m, t("Abrir Gorrión", "Open Gorrión")) { [abrir] in abrir(nil) }
        poner(m, t("Historial", "History")) { [abrir] in abrir(.historial) }
        poner(m, t("Ajustes", "Settings")) { [abrir] in abrir(.ajustes) }
        m.addItem(.separator())
        poner(m, t("Salir", "Quit")) { NSApp.terminate(nil) }
    }

    private func recorte(_ t: String, _ n: Int) -> String {
        let u = t.replacingOccurrences(of: "\n", with: " ")
        return u.count > n ? u.prefix(n).trimmingCharacters(in: .whitespaces) + "…" : u
    }

    private func poner(_ m: NSMenu, _ t: String, activo: Bool = true, marcado: Bool = false, atajo: Shortcut? = nil, _ a: @escaping @MainActor () -> Void) {
        let destino = Accion(a)
        let i = NSMenuItem(title: t, action: #selector(Accion.ejecutar), keyEquivalent: "")
        i.target = destino
        i.representedObject = destino
        i.isEnabled = activo
        i.state = marcado ? .on : .off
        if let atajo { i.badge = NSMenuItemBadge(string: Formato.teclas(atajo).joined()) }
        m.addItem(i)
    }
}

@MainActor
private final class Accion: NSObject {
    let cuerpo: @MainActor () -> Void
    init(_ c: @escaping @MainActor () -> Void) { cuerpo = c }
    @objc func ejecutar() { cuerpo() }
}
