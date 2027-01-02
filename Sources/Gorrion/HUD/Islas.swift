import SwiftUI
import GorrionCore

enum EstiloIsla: String, CaseIterable, Identifiable {
    case consola, minima, larga, circulo, gorrion, onda
    var id: String { rawValue }

    static func de(_ s: String) -> EstiloIsla { EstiloIsla(rawValue: s) ?? .consola }

    var suelta: Bool { self == .gorrion || self == .onda }

    var nombre: String {
        switch self {
        case .consola: t("Consola", "Console")
        case .minima: t("Mínima", "Minimal")
        case .larga: t("Larga", "Long")
        case .circulo: t("Círculo", "Circle")
        case .gorrion: t("Gorrión", "Sparrow")
        case .onda: t("Onda", "Wave")
        }
    }
}

enum PulsoIsla: Equatable { case espera, graba(Date), trabaja(Date), listo }

extension VistaHUD {
    private var pulso: PulsoIsla {
        switch fase {
        case .abriendo, .nada: .espera
        case .grabando(let d): .graba(d)
        case .transcribiendo(let d): .trabaja(d)
        case .aviso: .listo
        }
    }

    private var enMarcha: Bool { modelo.phase != .idle }

    // CRÍTICO: las islas ligeras no tienen texto; lo que hay que leer (fallos, micro sin señal, audio enviado a una API) sale siempre escrito.
    var pideTexto: Bool {
        switch fase {
        case .abriendo, .grabando: estado.sinSenal
        case .transcribiendo: modelo.rescue != nil
        case .aviso(.delivered(_, pasted: true, fallback: nil, incomplete: false)): false
        case .aviso: true
        case .nada: false
        }
    }

    @ViewBuilder var ligera: some View {
        if pideTexto {
            HStack(spacing: 8) {
                contenido
                botones
            }
            .padding(.leading, 14).padding(.trailing, 5)
            .frame(height: 34)
            .capsulaLCD()
        } else {
            let abierta = estado.encima && enMarcha
            HStack(spacing: 8) {
                if abierta { cancelar }
                NucleoIsla(estilo: estilo, pulso: pulso, medidor: modelo.meter, negro: modelo.settings.darkBird && !abierta)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(rotuloAccesible)
                    .accessibilityActions {
                        if enMarcha { Button(t("Cancelar", "Cancel")) { modelo.cancel() } }
                        if canta { Button(t("Terminar y transcribir", "Finish and transcribe")) { modelo.finish() } }
                    }
                if abierta { terminar }
            }
            .padding(.horizontal, abierta ? 5 : 0)
            .frame(height: abierta ? max(34, estilo.alto) : estilo.alto)
            .modifier(CapsulaSi(puesta: abierta || !estilo.suelta))
        }
    }

    private var rotuloAccesible: String {
        switch fase {
        case .abriendo: t("Abriendo micro", "Opening mic")
        case .grabando: t("Grabando", "Recording")
        case .transcribiendo: t("Transcribiendo", "Transcribing")
        case .aviso(.delivered(let n, _, _, _)): Formato.palabras(n)
        default: "Gorrión"
        }
    }

    @ViewBuilder private var botones: some View {
        switch fase {
        case .aviso(.cancelled(let id)):
            Button(t("Recuperar", "Recover")) { modelo.retranscribe(id, with: nil); cerrar() }.buttonStyle(EstiloCapsula(principal: true))
        case .aviso(.failed(let id?, _, _)):
            HStack(spacing: 4) {
                Button(t("Ver", "View")) { abrirHistorial(id); cerrar() }.buttonStyle(EstiloCapsula())
                Button(t("Transcribir", "Transcribe")) { modelo.retranscribe(id, with: nil); cerrar() }.buttonStyle(EstiloCapsula(principal: true))
            }
        case .aviso:
            Button(action: cerrar) { Image(systemName: "xmark") }.buttonStyle(EstiloCapsula(redonda: true)).accessibilityLabel(t("Cerrar", "Close"))
        default:
            HStack(spacing: 4) { cancelar; if canta { terminar } }
        }
    }

    private var cancelar: some View {
        Button { modelo.cancel() } label: { Image(systemName: "xmark") }
            .buttonStyle(EstiloCapsula(redonda: true)).help(t("Cancelar", "Cancel")).accessibilityLabel(t("Cancelar", "Cancel"))
    }

    private var terminar: some View {
        Button { modelo.finish() } label: { Image(systemName: "checkmark") }
            .buttonStyle(EstiloCapsula(principal: true, redonda: true)).disabled(!canta)
            .help(t("Terminar", "Finish")).accessibilityLabel(t("Terminar y transcribir", "Finish and transcribe"))
    }
}

extension EstiloIsla {
    var alto: CGFloat {
        switch self {
        case .consola: 40
        case .minima: 26
        case .larga: 18
        case .circulo: 48
        case .gorrion: 56
        case .onda: 34
        }
    }
}

/// Lo que se ve de cada isla ligera, sin botones ni avisos. Lo usan la isla y la muestra de Apariencia.
struct NucleoIsla: View {
    let estilo: EstiloIsla
    let pulso: PulsoIsla
    let medidor: any AudioMeter
    /// Solo cambia el gorrión suelto. Con los botones abiertos hay fondo negro y vuelve a blanco.
    var negro = false
    @Environment(\.muestraParada) private var parada

    private var graba: Bool { if case .graba = pulso { true } else { false } }

    var body: some View {
        switch estilo {
        case .consola: EmptyView()
        case .minima:
            HStack(spacing: 7) {
                switch pulso {
                case .graba(let d):
                    Circle().fill(Tono.naranja).frame(width: 7, height: 7)
                    if parada {
                        Text(Formato.reloj(12)).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                    } else {
                        TimelineView(.periodic(from: d, by: 1)) { t in
                            Text(Formato.reloj(t.date.timeIntervalSince(d))).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                        }
                    }
                case .trabaja(let d): PuntosHUD(desde: d).frame(width: 34)
                case .listo: hecho
                case .espera: Circle().fill(Tono.luzBaja).frame(width: 7, height: 7)
                }
            }
            .padding(.horizontal, 10).frame(minWidth: 26)
        case .larga:
            Group {
                switch pulso {
                case .graba: OndaHUD(medidor: medidor, alto: 10)
                case .trabaja(let d): PuntosHUD(desde: d)
                case .listo: Capsule().fill(Tono.naranja).frame(height: 2)
                case .espera: Capsule().fill(Tono.luzBaja).frame(height: 2)
                }
            }
            .frame(width: 236).padding(.horizontal, 12)
        case .circulo:
            AveHUD(medidor: medidor, canta: graba)
                .scaleEffect(0.9).offset(x: -1, y: 1)
                .frame(width: 48, height: 48)
                .overlay { AroIsla(pulso: pulso, medidor: medidor).padding(3) }
        case .gorrion:
            AveSuelta(medidor: medidor, pulso: pulso, negro: negro)
        case .onda:
            OndaSuelta(medidor: medidor, pulso: pulso).frame(width: 132, height: 34)
        }
    }

    private var hecho: some View {
        Image(systemName: "checkmark").font(.system(size: 10, weight: .bold)).foregroundStyle(Tono.naranja)
    }
}

private struct AroIsla: View {
    let pulso: PulsoIsla
    let medidor: any AudioMeter
    @Environment(\.accessibilityReduceMotion) private var quieto
    @Environment(\.muestraParada) private var detenida
    @Environment(\.ritmoMuestra) private var ritmo

    var body: some View {
        ZStack {
            Circle().stroke(Tono.linea, lineWidth: 1.5)
            switch pulso {
            case .espera: EmptyView()
            case .listo: Circle().stroke(Tono.naranja, lineWidth: 1.5)
            case .graba:
                let acento = Acento.actual.nsColor.cgColor
                Lienzo(ritmo: ritmo, parado: detenida) { c, tam, _ in
                    let v = medidor.levels(count: 6)
                    let parte = 0.06 + 0.94 * min(1, CGFloat(v.reduce(0, +)) / CGFloat(max(1, v.count)) * 1.3)
                    c.setStrokeColor(acento); c.setLineWidth(1.5); c.setLineCap(.round)
                    c.addArc(center: CGPoint(x: tam.width / 2, y: tam.height / 2), radius: tam.width / 2 - 1, startAngle: .pi / 2 - parte * .pi, endAngle: .pi / 2 + parte * .pi, clockwise: false)
                    c.strokePath()
                }
                .padding(-1)
            case .trabaja(let d):
                Lienzo(ritmo: 20, parado: quieto || detenida) { c, tam, ahora in
                    let giro = quieto ? 0 : ahora.timeIntervalSince(d) * 300 * .pi / 180
                    let inicio = -.pi / 2 + giro
                    c.setStrokeColor(gray: 0.955, alpha: 1); c.setLineWidth(1.5); c.setLineCap(.round)
                    c.addArc(center: CGPoint(x: tam.width / 2, y: tam.height / 2), radius: tam.width / 2 - 1, startAngle: inicio, endAngle: inicio + 0.22 * 2 * .pi, clockwise: false)
                    c.strokePath()
                }
                .padding(-1)
            }
        }
    }
}

private struct AveSuelta: View {
    let medidor: any AudioMeter
    let pulso: PulsoIsla
    let negro: Bool
    @Environment(\.accessibilityReduceMotion) private var quieto
    @Environment(\.muestraParada) private var detenida

    var body: some View {
        Group {
            switch pulso {
            case .graba where !quieto:
                Pico(medidor: medidor, activo: !detenida) { cuadro(["cerrado", "medio", "abierto"][$0]) }
            case .trabaja(let d):
                TimelineView(.animation(minimumInterval: 1 / 20, paused: quieto || detenida)) { t in
                    cuadro("cerrado").opacity(quieto ? 0.7 : 0.8 + 0.2 * cos(t.date.timeIntervalSince(d) * 6))
                }
            default: cuadro("cerrado")
            }
        }
        .frame(width: 56, height: 56)
    }

    private func cuadro(_ n: String) -> some View {
        Image(nsImage: Recursos.imagen("lcd-\(n)")).resizable().renderingMode(.template).interpolation(.high).scaledToFit()
            .foregroundStyle(negro ? Tono.pantalla : Tono.luz)
    }
}

private struct OndaSuelta: View {
    let medidor: any AudioMeter
    let pulso: PulsoIsla
    @Environment(\.accessibilityReduceMotion) private var quieto
    @Environment(\.muestraParada) private var detenida
    @Environment(\.ritmoMuestra) private var ritmo
    private static let barras = 22

    var body: some View {
        let acento = Acento.actual.nsColor.cgColor
        Lienzo(ritmo: ritmo, parado: parada || detenida) { c, tam, ahora in
            let alturas = alturas(ahora)
            let paso = tam.width / CGFloat(alturas.count)
            let barras = alturas.enumerated().map { i, a in
                let h = 3 + a * (tam.height - 7)
                return CGRect(x: (CGFloat(i) + 0.5) * paso - 1.5, y: (tam.height - h) / 2, width: 3, height: h)
            }
            c.setFillColor(gray: 0.045, alpha: 1)
            for r in barras { c.barra(r.insetBy(dx: -1.25, dy: -1.25), radio: 2.75) }
            c.fillPath()
            c.setFillColor(acento)
            for r in barras { c.barra(r, radio: 1.5) }
            c.fillPath()
        }
    }

    private var parada: Bool {
        switch pulso { case .graba: false; case .trabaja: quieto; case .espera, .listo: true }
    }

    private func alturas(_ ahora: Date) -> [CGFloat] {
        let n = Self.barras
        switch pulso {
        case .graba:
            // Los niveles más nuevos nacen en el centro y salen hacia los lados.
            let v = medidor.levels(count: n / 2)
            return (0..<n).map { i in
                let d = i < n / 2 ? n / 2 - 1 - i : i - n / 2
                let j = v.count - 1 - d
                return j >= 0 ? min(1, CGFloat(v[j])) * (1 - 0.6 * CGFloat(d) / CGFloat(n / 2)) : 0
            }
        case .trabaja(let desde) where !quieto:
            let s = ahora.timeIntervalSince(desde)
            return (0..<n).map { CGFloat(max(0, sin(s * 7 - Double($0) * 0.45))) * 0.3 }
        default: return Array(repeating: 0, count: n)
        }
    }
}

struct EstiloCapsula: ButtonStyle {
    var principal = false
    var redonda = false
    func makeBody(configuration: Configuration) -> some View { Cuerpo(c: configuration, principal: principal, redonda: redonda) }

    struct Cuerpo: View {
        let c: ButtonStyleConfiguration
        let principal: Bool
        let redonda: Bool
        @State private var encima = false
        @Environment(\.isEnabled) private var activa
        var body: some View {
            c.label
                .font(redonda ? .system(size: 10, weight: .bold) : Letra.media(11))
                .foregroundStyle(principal && activa ? Tono.sobreNaranja : Tono.luz)
                .fixedSize()
                .padding(.horizontal, redonda ? 0 : 10)
                .frame(width: redonda ? 24 : nil, height: 24)
                .background(principal && activa ? Tono.naranja : encima ? Tono.linea.opacity(1.6) : Tono.pantallaActiva, in: Capsule())
                .opacity(activa ? (c.isPressed ? 0.7 : 1) : 0.4)
                .contentShape(Capsule())
                .onHover { encima = $0 }
        }
    }
}

struct CapsulaSi: ViewModifier {
    let puesta: Bool
    @ViewBuilder func body(content: Content) -> some View {
        if puesta { content.capsulaLCD() } else { content.contentShape(Rectangle()) }
    }
}

extension View {
    func capsulaLCD() -> some View {
        background {
            ZStack {
                Capsule().fill(Color(gris: 0.2))
                Capsule().fill(Tono.pantalla).padding(1)
            }
        }
            .contentShape(Capsule())
    }
}
