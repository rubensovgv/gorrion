import AppKit
import SwiftUI
import GorrionCore

/// La isla con voz simulada, igual en las muestras de Apariencia y en «Ver en pantalla».
struct IslaDeMuestra: View {
    let estilo: EstiloIsla
    let pulso: PulsoIsla
    let voz: VozDeMuestra
    var negro = false
    @Environment(\.muestraParada) private var parada
    private var graba: Bool { if case .graba = pulso { true } else { false } }

    var body: some View {
        if estilo == .consola {
            CajaConsola(medidor: voz, canta: graba) {
                HStack(spacing: 7) {
                    switch pulso {
                    case .graba(let d):
                        if parada {
                            Text(Formato.reloj(12)).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                                .frame(minWidth: 24, alignment: .leading)
                        } else {
                            TimelineView(.periodic(from: d, by: 1)) { t in
                                Text(Formato.reloj(t.date.timeIntervalSince(d))).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                            }
                            .frame(minWidth: 24, alignment: .leading)
                        }
                        OndaHUD(medidor: voz).frame(minWidth: 48)
                    case .trabaja(let d):
                        Text(t("Transcribiendo", "Transcribing")).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                        PuntosHUD(desde: d).frame(minWidth: 40)
                    case .listo, .espera:
                        Text(Formato.palabras(12)).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                    }
                }
            } teclas: {
                BloqueTeclas(radio: 7) {
                    HStack(spacing: Junta.grosor) {
                        tecla("xmark", Tono.serigrafia, Tono.tecla)
                        if pulso != .listo { tecla("checkmark", graba ? Tono.sobreNaranja : Tono.serigrafia.opacity(0.35), graba ? Tono.naranja : Tono.tecla) }
                    }
                }.frame(width: pulso == .listo ? 28 : 56)
            }
        } else {
            NucleoIsla(estilo: estilo, pulso: pulso, medidor: voz, negro: negro)
                .frame(height: estilo.alto)
                .modifier(CapsulaSi(puesta: !estilo.suelta))
                .fixedSize()
        }
    }

    private func tecla(_ s: String, _ c: Color, _ fondo: Color) -> some View {
        Image(systemName: s).font(.system(size: 10, weight: .bold)).foregroundStyle(c)
            .frame(maxWidth: .infinity, maxHeight: .infinity).background(fondo)
    }
}

/// Voz simulada para que las muestras se muevan sin abrir el micrófono.
final class VozDeMuestra: AudioMeter {
    private let quieta: Bool
    init(quieta: Bool) { self.quieta = quieta }

    private func nivel(_ s: Double) -> Float {
        let frase = max(0, sin(s * 1.9) * 0.6 + 0.5)
        return Float(min(1, frase * (0.25 + abs(sin(s * 9.3) * cos(s * 5.1)) * 0.9)))
    }
    private var ahora: Double { quieta ? 4 : Date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1000) }
    var level: Float { nivel(ahora) }
    func levels(count: Int) -> [Float] { (0..<count).map { nivel(ahora - Double(count - $0) * 0.035) } }
}

/// Enseña la isla elegida en su sitio real de la pantalla, sin micrófono y sin robar el foco.
@MainActor @Observable
final class EnsayoIsla {
    private(set) var pulso: PulsoIsla?
    @ObservationIgnored private(set) var panel: PanelHUD?
    @ObservationIgnored private var tarea: Task<Void, Never>?

    func ver(_ modelo: any GorrionModel, quieto: Bool, visible: Bool = true) {
        parar()
        guard modelo.phase == .idle, modelo.notice == nil else { return }
        let p = PanelHUD.nuevo(), voz = VozDeMuestra(quieta: quieto)
        // CRÍTICO: un aviso de verdad atrasado puede salir con la muestra puesta; la muestra va siempre por debajo.
        p.level = NSWindow.Level(rawValue: p.level.rawValue - 1)
        p.isMovableByWindowBackground = false
        p.hasShadow = false
        let marco = PanelHUD.sitio(CGSize(width: 320, height: 72), modelo)
        p.contentView = NSHostingView(rootView: Escena(modelo: modelo, ensayo: self, voz: voz))
        p.setFrame(marco, display: true)
        panel = p
        pulso = .graba(.now)
        if visible { p.orderFrontRegardless() }
        vigilar(modelo, p)
        tarea = Task { [weak self] in
            for (s, siguiente) in [(3.2, PulsoIsla?.some(.trabaja(.now.addingTimeInterval(3.2)))), (1.4, .some(.listo)), (0.9, nil)] {
                try? await Task.sleep(for: .seconds(s))
                guard !Task.isCancelled, let self else { return }
                if let siguiente { self.pulso = siguiente } else { self.parar() }
            }
        }
    }

    private func vigilar(_ modelo: any GorrionModel, _ suya: PanelHUD) {
        withObservationTracking { _ = modelo.phase; _ = modelo.noticeID } onChange: { [weak self, weak suya] in
            Task { @MainActor in if let self, let suya, self.panel === suya { self.parar() } }
        }
    }

    func parar() {
        tarea?.cancel(); tarea = nil
        panel?.contentView = nil; panel?.close(); panel = nil
        pulso = nil
    }

    private struct Escena: View {
        let modelo: any GorrionModel
        let ensayo: EnsayoIsla
        let voz: VozDeMuestra
        var body: some View {
            if let p = ensayo.pulso {
                IslaDeMuestra(estilo: .de(modelo.settings.hudStyle), pulso: p, voz: voz, negro: modelo.settings.darkBird)
                    .fixedSize()
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                    .accessibilityHidden(true)
            }
        }
    }
}

/// Un trozo de la parte baja de la pantalla, casi a tamaño real: el Dock sigue por los dos lados.
struct EscritorioDeMuestra: View {
    var claro = false
    var body: some View {
        ZStack(alignment: .bottom) {
            Color.clear.overlay { Image(nsImage: Recursos.imagen(claro ? "escritorio-claro" : "escritorio")).resizable().interpolation(.high).scaledToFill() }.clipped()
            HStack(spacing: 5) {
                ForEach(Array(DockDeMuestra.iconos.enumerated()), id: \.offset) { _, i in
                    Image(nsImage: i).resizable().interpolation(.high).frame(width: 36, height: 36)
                }
            }
            .padding(.horizontal, 7).padding(.vertical, 5)
            .background(.white.opacity(0.28), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(.white.opacity(0.3), lineWidth: 0.5))
            .fixedSize().frame(width: 0)
            .padding(.bottom, 5)
        }
        .accessibilityHidden(true)
    }
}

@MainActor
enum DockDeMuestra {
    /// Las capturas de prueba no deben enseñar las apps de nadie.
    static var soloSistema = false
    private static var cache: [NSImage]?

    static func limpiar() { cache = nil }

    static var iconos: [NSImage] {
        if let cache { return cache }
        let sistema = ["/System/Library/CoreServices/Finder.app"]
            + ["Launchpad", "Mail", "Calendar", "Notes", "Music", "Photos", "System Settings", "Messages", "Maps"].map { "/System/Applications/\($0).app" }
        let suyas = soloSistema ? [] : (CFPreferencesCopyAppValue("persistent-apps" as CFString, "com.apple.dock" as CFString) as? [[String: Any]] ?? []).compactMap { a -> String? in
            let datos = (a["tile-data"] as? [String: Any])?["file-data"] as? [String: Any]
            guard let s = datos?["_CFURLString"] as? String else { return nil }
            return URL(string: s)?.path ?? s
        }
        let sitios = ["/Applications/", "/System/", NSHomeDirectory() + "/Applications/"]
        var vistas = Set<String>()
        let lista = ([sistema[0]] + suyas + sistema.dropFirst())
            .filter { r in sitios.contains { r.hasPrefix($0) } }
            .filter { $0.hasSuffix(".app") || $0.hasSuffix(".app/") }
            .filter { vistas.insert(($0 as NSString).standardizingPath).inserted && FileManager.default.fileExists(atPath: $0) }
            .prefix(9).map { ruta -> NSImage in
                let grande = NSWorkspace.shared.icon(forFile: ruta)
                let tam = NSSize(width: 36, height: 36)
                let img = NSImage(size: tam)
                img.lockFocus()
                NSGraphicsContext.current?.imageInterpolation = .high
                grande.draw(in: NSRect(origin: .zero, size: tam), from: .zero, operation: .copy, fraction: 1)
                img.unlockFocus()
                return img
            }
        cache = lista
        return lista
    }
}
