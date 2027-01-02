import SwiftUI
import GorrionCore

@MainActor @Observable
final class EstadoHUD {
    var aviso: Notice?
    var ultimo: Notice?
    var sinSenal = false
    var atrasado = false
    var encima = false
    var tamano = VistaHUD.tamano
}

struct VistaHUD: View {
    static let tamano = CGSize(width: 194, height: 40)
    let modelo: any GorrionModel
    let estado: EstadoHUD
    var abrirHistorial: (UUID?) -> Void = { _ in }

    enum Fase: Equatable { case abriendo, grabando(Date), transcribiendo(Date), aviso(Notice), nada }
    var fase: Fase {
        switch modelo.phase {
        case .starting: .abriendo
        case .recording(let d, _): .grabando(d)
        case .transcribing(let d, _): .transcribiendo(d)
        case .idle: (estado.aviso ?? estado.ultimo).map(Fase.aviso) ?? .nada
        }
    }

    var estilo: EstiloIsla { .de(modelo.settings.hudStyle) }

    var body: some View {
        Group {
            if estilo == .consola { CajaConsola(medidor: modelo.meter, canta: canta) { contenido } teclas: { teclas } } else { ligera }
        }
        .id(modelo.settings.interfaceLanguage)
        .fixedSize()
        .onHover { estado.encima = $0 }
        .onGeometryChange(for: CGSize.self) { $0.size } action: { estado.tamano = $0 }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
    }

    var canta: Bool { if case .grabando = fase { true } else { false } }

    private var enCurso: EngineID? { if case .transcribing(_, let m) = modelo.phase { m } else { nil } }
    private var sigueEnLocal: Bool { enCurso?.isCloud == false }

    // CRÍTICO: si el audio sale del Mac por un rescate, el panel lo dice siempre, aunque haya otro aviso delante.
    private func nube(_ e: EngineID?) -> String? { e?.isCloud == true ? Formato.motor(e) : nil }

    @ViewBuilder var contenido: some View {
        switch fase {
        case .nada: Color.clear
        case .abriendo:
            if estado.sinSenal { linea(t("El micro no da señal", "No signal from the mic")) } else { linea(t("Abriendo micro", "Opening mic")) }
        case .grabando(let desde):
            HStack(spacing: 7) {
                TimelineView(.periodic(from: desde, by: 1)) { t in
                    Text(Formato.reloj(t.date.timeIntervalSince(desde))).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                }
                .frame(minWidth: 24, alignment: .leading)
                if estado.sinSenal {
                    Text(t("El micro no da señal", "No signal from the mic")).font(Letra.normal(11)).foregroundStyle(Tono.aviso).lineLimit(1)
                } else {
                    OndaHUD(medidor: modelo.meter).frame(minWidth: 48)
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(estado.sinSenal ? t("Grabando. El micro no da señal", "Recording. No signal from the mic") : t("Grabando", "Recording"))
        case .transcribiendo(let desde):
            HStack(spacing: 7) {
                if modelo.rescue == .limit {
                    Text(t("Límite de la API", "API limit")).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                    Text(sigueEnLocal ? t("sigo en local", "using this Mac") : t("esperando", "waiting")).font(Letra.normal(11)).foregroundStyle(Tono.luzMedia).fixedSize()
                } else if modelo.rescue == .failed {
                    Text(t("Ha fallado", "It failed")).font(Letra.pixel(11)).foregroundStyle(Tono.aviso).fixedSize()
                    Text(t("Retranscribiendo", "Transcribing again")).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                    if let n = nube(enCurso) { Text(n).font(Letra.normal(11)).foregroundStyle(Tono.luzMedia).fixedSize() }
                } else {
                    Text(t("Transcribiendo", "Transcribing")).font(Letra.pixel(11)).foregroundStyle(Tono.luz).fixedSize()
                }
                PuntosHUD(desde: desde).frame(minWidth: 40)
            }
        case .aviso(let n):
            mensaje(n)
        }
    }

    // CRÍTICO: un aviso atrasado no puede decir «pega con ⌘V», porque el portapapeles ya puede tener otro dictado.
    private var copiado: String { estado.atrasado ? t("Sin pegar", "Not pasted") : t("Copiado", "Copied") }

    @ViewBuilder private func mensaje(_ n: Notice) -> some View {
        switch n {
        case .delivered(let w, let pegado, let reserva, true):
            linea(pegado ? Formato.palabras(w) : copiado, t("revisa el texto", "check the text"), Tono.aviso, nube(reserva))
        case .delivered(let w, let pegado, let reserva, _):
            if pegado { linea(Formato.palabras(w), reserva.map(Formato.motor)) }
            else { linea(copiado, estado.atrasado ? t("está en Historial", "it’s in History") : t("pega con ⌘V", "paste with ⌘V"), Tono.luzMedia, nube(reserva)) }
        case .cancelled: linea(t("Cancelado", "Cancelled"))
        case .noSpeech: linea(t("No se oye voz", "No speech heard"))
        case .noMicrophoneSignal: linea(t("El micro no da señal", "No signal from the mic"))
        case .failed(let id, let m, let api): if id == nil { linea(m, nube(api)) } else { linea(t("Audio guardado", "Audio saved"), nube(api)).help(m) }
        case .addedToDictionary(let palabra): linea(t("Añadido", "Added"), palabra)
        case .alreadyInDictionary(let palabra): linea(t("Ya estaba", "Already there"), palabra)
        case .nothingSelected: linea(t("Selecciona antes una palabra", "Select a word first"))
        }
    }

    private func linea(_ a: String, _ b: String? = nil, _ color: Color = Tono.luzMedia, _ c: String? = nil) -> some View {
        HStack(spacing: 6) {
            Text(a).font(Letra.pixel(11)).foregroundStyle(Tono.luz)
            if let b { Text(b).font(Letra.normal(11)).foregroundStyle(color) }
            if let c { Text(c).font(Letra.normal(11)).foregroundStyle(Tono.luzMedia) }
        }
        .lineLimit(1).truncationMode(.tail).frame(maxWidth: 300, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private var teclas: some View {
        switch fase {
        case .aviso(.cancelled(let id)):
            BloqueTeclas(radio: 7) {
                Button { modelo.retranscribe(id, with: nil); cerrar() } label: { rotulo(t("Recuperar", "Recover")) }.buttonStyle(EstiloTecla())
            }.fixedSize(horizontal: true, vertical: false)
        case .aviso(.failed(let id?, _, _)):
            BloqueTeclas(radio: 7) {
                HStack(spacing: Junta.grosor) {
                    Button { modelo.retranscribe(id, with: nil); cerrar() } label: { rotulo(t("Transcribir", "Transcribe")) }.buttonStyle(EstiloTecla())
                    Button { abrirHistorial(id); cerrar() } label: { rotulo(t("Ver", "View")) }.buttonStyle(EstiloTecla())
                }
            }.fixedSize(horizontal: true, vertical: false)
        case .aviso:
            BloqueTeclas(radio: 7) {
                Button(action: cerrar) { simbolo("xmark", Tono.serigrafia) }.buttonStyle(EstiloTecla()).accessibilityLabel(t("Cerrar", "Close"))
            }.frame(width: 28)
        default:
            BloqueTeclas(radio: 7) {
                HStack(spacing: Junta.grosor) {
                    Button { modelo.cancel() } label: { simbolo("xmark", Tono.serigrafia) }
                        .buttonStyle(EstiloTecla()).help(t("Cancelar", "Cancel")).accessibilityLabel(t("Cancelar", "Cancel"))
                    Button { modelo.finish() } label: { simbolo("checkmark", canta ? Tono.sobreNaranja : Tono.serigrafia) }
                        .buttonStyle(EstiloTecla(fondo: canta ? Tono.naranja : Tono.tecla)).disabled(!canta)
                        .help(t("Terminar", "Finish")).accessibilityLabel(t("Terminar y transcribir", "Finish and transcribe"))
                }
            }.frame(width: 56)
        }
    }

    private func rotulo(_ t: String) -> some View { Text(t).font(Letra.media(11)).foregroundStyle(Tono.serigrafia).fixedSize().padding(.horizontal, 9) }
    private func simbolo(_ n: String, _ c: Color) -> some View { Image(systemName: n).font(.system(size: 10, weight: .bold)).foregroundStyle(c) }
    func cerrar() { estado.aviso = nil; modelo.dismissNotice() }
}

struct CajaConsola<Contenido: View, Teclas: View>: View {
    let medidor: any AudioMeter
    let canta: Bool
    @ViewBuilder var contenido: Contenido
    @ViewBuilder var teclas: Teclas

    var body: some View {
        HStack(spacing: 4) {
            HStack(spacing: 6) {
                contenido.frame(maxWidth: .infinity, alignment: .leading)
                AveHUD(medidor: medidor, canta: canta)
            }
            .padding(.leading, 9).padding(.trailing, 3)
            .frame(maxHeight: .infinity)
            .background { ZStack { Tono.pantalla; TramaLCD() } }
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(.black, lineWidth: 1))
            teclas
        }
        .padding(4)
        .frame(height: VistaHUD.tamano.height)
        .frame(minWidth: VistaHUD.tamano.width)
        .fixedSize()
        .background(Tono.carcasa, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(.white.opacity(0.8), lineWidth: 1))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).stroke(.black.opacity(0.35), lineWidth: 0.5))
    }
}

extension EnvironmentValues {
    /// Solo lo ponen las muestras de Apariencia; la isla real no se para nunca.
    @Entry var muestraParada = false
    @Entry var ritmoMuestra: Double = 24
}

struct OndaHUD: View {
    let medidor: any AudioMeter
    var alto: CGFloat = 22
    @Environment(\.muestraParada) private var parada
    @Environment(\.ritmoMuestra) private var ritmo
    var body: some View {
        Lienzo(ritmo: ritmo, parado: parada) { c, tam, _ in
            let paso: CGFloat = 4, ancho: CGFloat = 2
            let v = medidor.levels(count: min(80, Int(tam.width / paso)))
            for (i, nivel) in v.enumerated() {
                let h = max(ancho, min(1, CGFloat(nivel)) * tam.height)
                c.setFillColor(gray: 0.955, alpha: 0.3 + 0.7 * CGFloat(i) / CGFloat(v.count))
                c.barra(CGRect(x: tam.width - CGFloat(v.count - i) * paso, y: (tam.height - h) / 2, width: ancho, height: h), radio: ancho / 2)
                c.fillPath()
            }
        }
        .frame(height: alto)
    }
}

struct PuntosHUD: View {
    let desde: Date
    @Environment(\.accessibilityReduceMotion) private var quieto
    var body: some View {
        Lienzo(ritmo: 16, parado: quieto) { c, tam, ahora in
            let paso: CGFloat = 4
            let n = Int(tam.width / paso)
            guard n > 0 else { return }
            let cabeza = Int(ahora.timeIntervalSince(desde) * 16) % (n + 5)
            for i in 0..<n {
                let d = cabeza - i
                c.setFillColor(gray: 0.955, alpha: (0..<5).contains(d) ? 1 - CGFloat(d) * 0.17 : 0.22)
                c.fillEllipse(in: CGRect(x: CGFloat(i) * paso, y: tam.height / 2 - 1, width: 2, height: 2))
            }
        }
        .frame(height: 22).accessibilityHidden(true)
    }
}

struct AveHUD: View {
    let medidor: any AudioMeter
    let canta: Bool
    @Environment(\.accessibilityReduceMotion) private var quieto
    @Environment(\.muestraParada) private var parada

    var body: some View {
        Pico(medidor: medidor, activo: canta && !quieto && !parada) { cuadro($0) }
        .accessibilityHidden(true)
    }

    private func cuadro(_ i: Int) -> some View {
        Image(nsImage: Recursos.imagen(["lcd-cerrado", "lcd-medio", "lcd-abierto"][i]))
            .resizable().interpolation(.high).scaledToFill()
            .frame(width: 33, height: 36, alignment: .top)
            .offset(y: i == 2 ? 2.5 : 3.5)
            .frame(width: 33, height: 32, alignment: .top)
    }
}
