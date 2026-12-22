import SwiftUI
import AppKit
import GorrionCore

struct PantallaAtajos: View {
    let modelo: any GorrionModel
    @State private var capturando: ShortcutAction?

    private let orden: [(ShortcutAction, String, String?)] = [
        (.toggle, t("Activar y parar", "Start and stop"), nil),
        (.hold, t("Mantener para hablar", "Hold to talk"), nil),
        (.cancel, t("Cancelar", "Cancel"), nil),
        (.addToDictionary, t("Añadir la selección al diccionario", "Add selection to dictionary"), nil),
        (.pasteLast, t("Pegar la última transcripción", "Paste last transcription"), nil),
    ]

    var body: some View {
        ScrollView {
            VStack(spacing: 0) {
                ForEach(orden, id: \.0) { a, titulo, detalle in
                    HStack(spacing: 12) {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(titulo).font(Letra.normal(14)).foregroundStyle(Tono.luz)
                            if let p = modelo.shortcutProblems[a] {
                                Text(aviso(p)).font(Letra.normal(12)).foregroundStyle(Tono.aviso)
                            } else if let detalle {
                                Text(detalle).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia)
                            }
                        }
                        Spacer()
                        if capturando == a {
                            CapturaAtajo(admiteSuelto: a == .hold, admiteEscape: a == .cancel) { s in
                                if let s { modelo.setShortcut(s, for: a) }
                                terminar()
                            }
                            .frame(width: 190, height: 34)
                        } else {
                            if modelo.shortcuts[a] != nil {
                                Button { modelo.setShortcut(nil, for: a) } label: { Image(systemName: "xmark").font(.system(size: 11)) }
                                    .buttonStyle(EstiloLCD(peso: .mudo)).help(t("Quitar", "Remove")).accessibilityLabel(t("Quitar atajo de \(titulo)", "Remove shortcut for \(titulo)"))
                            }
                            Button { modelo.beginCapturingShortcut(); capturando = a } label: {
                                teclas(modelo.shortcuts[a]).padding(.horizontal, 6).frame(height: 38)
                                    .background(Tono.pantallaAlta, in: RoundedRectangle(cornerRadius: 9, style: .continuous))
                            }
                            .buttonStyle(.plain).help(t("Cambiar", "Change")).accessibilityLabel(t("Cambiar atajo de \(titulo)", "Change shortcut for \(titulo)"))
                        }
                    }
                    .frame(height: 64)
                    .overlay(alignment: .bottom) { Raya() }
                }
            }
            .padding(.horizontal, 28)
        }
        .scrollIndicators(.never)
        .onDisappear { if capturando != nil { terminar() } }
    }

    private func terminar() { capturando = nil; modelo.endCapturingShortcut() }

    @ViewBuilder private func teclas(_ s: Shortcut?) -> some View {
        if let s {
            HStack(spacing: 4) { ForEach(Array(Formato.teclas(s).enumerated()), id: \.offset) { Tecla(texto: $0.element) } }
        } else {
            Text(t("Elegir atajo", "Set shortcut")).font(Letra.media(12)).foregroundStyle(Tono.luz).padding(.horizontal, 8)
        }
    }

    private func aviso(_ p: ShortcutProblem) -> String {
        switch p {
        case .usedBySystem: t("macOS ya usa esta combinación", "macOS already uses this shortcut")
        case .usedByOtherApp: t("Otra app abierta ya usa esta combinación", "Another open app already uses this shortcut")
        case .duplicated(let a): t("Ya está en ", "Already used by ") + (orden.first { $0.0 == a }?.1 ?? "")
        }
    }
}

struct CapturaAtajo: NSViewRepresentable {
    let admiteSuelto: Bool
    let admiteEscape: Bool
    let alTerminar: (Shortcut?) -> Void
    func makeNSView(context: Context) -> Vista { let v = Vista(); v.admiteSuelto = admiteSuelto; v.admiteEscape = admiteEscape; v.alTerminar = alTerminar; return v }
    func updateNSView(_ v: Vista, context: Context) { v.alTerminar = alTerminar }

    final class Vista: NSView {
        var alTerminar: ((Shortcut?) -> Void)?
        var admiteSuelto = false
        var admiteEscape = false
        private var suelto: UInt16?
        private var modificadores: NSEvent.ModifierFlags = []
        override var acceptsFirstResponder: Bool { true }
        override var isFlipped: Bool { true }
        override func viewDidMoveToWindow() { DispatchQueue.main.async { [weak self] in self.map { _ = $0.window?.makeFirstResponder($0) } } }
        override func mouseDown(with e: NSEvent) { alTerminar?(nil) }

        private func limpia(_ m: NSEvent.ModifierFlags) -> NSEvent.ModifierFlags { m.intersection([.control, .option, .shift, .command]) }

        override func performKeyEquivalent(with e: NSEvent) -> Bool { keyDown(with: e); return true }
        override func keyDown(with e: NSEvent) {
            suelto = nil
            let m = limpia(e.modifierFlags)
            if e.keyCode == 53 && admiteEscape { alTerminar?(Shortcut(keyCode: 53, modifiers: m.rawValue)); return }
            if e.keyCode == 53 && m.isEmpty { alTerminar?(nil); return }
            let funcion = (96...122).contains(e.keyCode)
            guard !m.subtracting(.shift).isEmpty || funcion else { NSSound.beep(); return }
            alTerminar?(Shortcut(keyCode: e.keyCode, modifiers: m.rawValue))
        }
        override func flagsChanged(with e: NSEvent) {
            let ahora = e.modifierFlags.intersection([.control, .option, .shift, .command, .function])
            if ahora.isEmpty {
                if admiteSuelto, let s = suelto, [54, 61, 63].contains(s) { alTerminar?(Shortcut(keyCode: s, modifiers: modificadores.rawValue)); return }
                suelto = nil
            } else {
                suelto = modificadores.isEmpty ? e.keyCode : nil
            }
            modificadores = ahora
            needsDisplay = true
        }
        override func draw(_ r: NSRect) {
            let c = NSBezierPath(roundedRect: bounds.insetBy(dx: 0.75, dy: 0.75), xRadius: 8, yRadius: 8)
            NSColor(white: 0.105, alpha: 1).setFill(); c.fill()
            Acento.actual.nsColor.setStroke(); c.lineWidth = 1.5; c.stroke()
            var t = ""
            for (f, s) in [(NSEvent.ModifierFlags.function, "fn "), (.control, "⌃ "), (.option, "⌥ "), (.shift, "⇧ "), (.command, "⌘ ")] where modificadores.contains(f) { t += s }
            let a = NSAttributedString(string: t.isEmpty ? GorrionCore.t("Pulsa las teclas", "Press the keys") : t, attributes: [
                .font: NSFont(name: "Geist-Medium", size: 12) ?? .systemFont(ofSize: 12), .foregroundColor: NSColor(white: 0.955, alpha: 1)])
            let z = a.size()
            a.draw(at: NSPoint(x: (bounds.width - z.width) / 2, y: (bounds.height - z.height) / 2))
        }
        override func isAccessibilityElement() -> Bool { true }
        override func accessibilityLabel() -> String? { t("Pulsa las teclas del atajo nuevo", "Press the keys for the new shortcut") }
    }
}
