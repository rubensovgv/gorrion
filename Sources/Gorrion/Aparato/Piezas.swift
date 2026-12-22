import SwiftUI
import GorrionCore

enum Junta { static let grosor: CGFloat = 1 }

struct BloqueTeclas<Contenido: View>: View {
    var radio: CGFloat = 12
    @ViewBuilder var contenido: Contenido
    var body: some View {
        contenido
            .clipShape(RoundedRectangle(cornerRadius: radio - Junta.grosor, style: .continuous))
            .padding(Junta.grosor)
            .background(Tono.junta, in: RoundedRectangle(cornerRadius: radio, style: .continuous))
    }
}

struct EstiloTecla: ButtonStyle {
    var hundida = false
    var fondo: Color = Tono.tecla
    func makeBody(configuration: Configuration) -> some View { Cuerpo(c: configuration, hundida: hundida, fondo: fondo) }

    struct Cuerpo: View {
        let c: ButtonStyleConfiguration
        let hundida: Bool
        let fondo: Color
        @State private var encima = false
        @Environment(\.isEnabled) private var activa
        var body: some View {
            c.label
                .opacity(activa ? 1 : 0.35)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background { Rectangle().fill(hundida || c.isPressed ? Tono.teclaHundida : (encima && activa ? .white : fondo)) }
                .contentShape(Rectangle())
                .onHover { encima = $0 }
                .animation(.easeOut(duration: 0.12), value: encima)
                .animation(.easeOut(duration: 0.08), value: c.isPressed)
        }
    }
}

struct Led: View {
    var encendido: Bool
    var body: some View {
        Circle().fill(encendido ? Tono.naranja : Tono.rejilla.opacity(0.7)).frame(width: 6, height: 6)
    }
}

struct EstiloLCD: ButtonStyle {
    enum Peso { case principal, normal, mudo }
    var peso: Peso = .normal
    func makeBody(configuration: Configuration) -> some View { Cuerpo(c: configuration, peso: peso) }

    struct Cuerpo: View {
        let c: ButtonStyleConfiguration
        let peso: Peso
        @State private var encima = false
        @Environment(\.isEnabled) private var activa
        var body: some View {
            c.label
                .font(Letra.media(12))
                .lineLimit(1)
                .foregroundStyle(peso == .principal && activa ? Tono.sobreNaranja : (peso == .mudo && !encima ? Tono.luzMedia : Tono.luz))
                .padding(.horizontal, peso == .mudo ? 8 : 12)
                .frame(height: 28)
                .background(fondo, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                .contentShape(Rectangle())
                .opacity(activa ? (c.isPressed ? 0.75 : 1) : 0.5)
                .onHover { encima = $0 }
                .animation(.easeOut(duration: 0.12), value: encima)
        }
        private var fondo: Color {
            switch peso {
            case .principal: activa ? Tono.naranja : Tono.pantallaActiva
            case .normal: encima ? Tono.linea.opacity(1.4) : Tono.pantallaActiva
            case .mudo: encima ? Tono.pantallaAlta : .clear
            }
        }
    }
}

struct InterruptorLCD: View {
    @Binding var activo: Bool
    var etiqueta: String
    var body: some View {
        Button { activo.toggle() } label: {
            RoundedRectangle(cornerRadius: 6, style: .continuous)
                .fill(activo ? Tono.naranja : Tono.pantallaActiva)
                .frame(width: 36, height: 20)
                .overlay(alignment: activo ? .trailing : .leading) {
                    RoundedRectangle(cornerRadius: 4, style: .continuous)
                        .fill(activo ? Tono.sobreNaranja : Tono.luzMedia)
                        .frame(width: 14, height: 14).padding(3)
                }
                .frame(height: 28)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .animation(.easeOut(duration: 0.14), value: activo)
        .accessibilityLabel(etiqueta)
        .accessibilityAddTraits(.isToggle)
        .accessibilityValue(activo ? t("Activado", "On") : t("Desactivado", "Off"))
    }
}

struct SinMoverVentana: NSViewRepresentable {
    final class Vista: NSView { override var mouseDownCanMoveWindow: Bool { false } }
    func makeNSView(context: Context) -> Vista { Vista() }
    func updateNSView(_ v: Vista, context: Context) {}
}

struct VolumenLCD: View {
    @Binding var valor: Double
    var etiqueta: String
    var alSoltar: () -> Void
    @FocusState private var foco: Bool
    private static let pasos = 10, paso: CGFloat = 8
    private var nivel: Int { Self.nivel(valor) }

    static func nivel(_ v: Double) -> Int { min(pasos, max(1, Int((v * Double(pasos)).rounded()))) }
    static func valor(en x: CGFloat) -> Double { Double(min(pasos, max(1, Int((x / paso).rounded(.up))))) / Double(pasos) }

    var body: some View {
        HStack(alignment: .center, spacing: 0) {
            ForEach(1...Self.pasos, id: \.self) { i in
                RoundedRectangle(cornerRadius: 1.5, style: .continuous)
                    .fill(i <= nivel ? Tono.luz : Tono.pantallaActiva)
                    .frame(width: 4, height: 4 + CGFloat(i) * 1.4)
                    .frame(width: Self.paso)
            }
        }
        .frame(height: 28)
        .contentShape(Rectangle())
        .background(SinMoverVentana())
        .focusable(interactions: .activate).focusEffectDisabled().focused($foco)
        .overlay(alignment: .bottom) { if foco { Rectangle().fill(Tono.luzMedia).frame(height: 1) } }
        .onMoveCommand { d in
            switch d {
            case .left, .down: mover(-1)
            case .right, .up: mover(1)
            default: break
            }
        }
        .gesture(DragGesture(minimumDistance: 0).onChanged { poner(Self.valor(en: $0.location.x)) }.onEnded { _ in alSoltar() })
        .accessibilityElement()
        .accessibilityLabel(etiqueta)
        .accessibilityValue("\(nivel * 100 / Self.pasos) %")
        .accessibilityAdjustableAction { mover($0 == .increment ? 1 : -1) }
    }

    private func mover(_ n: Int) {
        poner(Double(min(Self.pasos, max(1, nivel + n))) / Double(Self.pasos))
        alSoltar()
    }

    private func poner(_ v: Double) { if v != valor { valor = v } }
}

struct SelectorLCD<Valor: Hashable>: View {
    let etiqueta: String
    let opciones: [(Valor, String)]
    var elegido: String? = nil
    @Binding var valor: Valor
    var body: some View {
        Menu {
            Picker(etiqueta, selection: $valor) {
                ForEach(opciones, id: \.0) { Text($0.1).tag($0.0) }
            }.pickerStyle(.inline).labelsHidden()
        } label: {
            HStack(spacing: 8) {
                Text(elegido ?? opciones.first { $0.0 == valor }?.1 ?? "").lineLimit(1)
                Image(systemName: "chevron.down").font(.system(size: 9, weight: .semibold)).foregroundStyle(Tono.luzMedia)
            }
            .font(Letra.media(12)).foregroundStyle(Tono.luz)
            .padding(.horizontal, 12).frame(height: 28)
            .background(Tono.pantallaActiva, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
        }
        .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden).fixedSize()
        .accessibilityLabel(etiqueta)
    }
}

struct CampoLCD: View {
    let marcador: String
    @Binding var texto: String
    var icono: String? = nil
    var secreto = false
    var alEnviar: () -> Void = {}
    @FocusState private var foco: Bool
    var body: some View {
        HStack(spacing: 8) {
            if let icono { Image(systemName: icono).font(.system(size: 11)).foregroundStyle(Tono.luzMedia) }
            Group {
                if secreto {
                    SecureField("", text: $texto, prompt: Text(marcador).foregroundStyle(Tono.luzBaja))
                } else {
                    TextField("", text: $texto, prompt: Text(marcador).foregroundStyle(Tono.luzBaja))
                }
            }
            .textFieldStyle(.plain).font(Letra.normal(13)).foregroundStyle(Tono.luz).tint(Tono.naranja)
            .focused($foco).onSubmit(alEnviar).accessibilityLabel(marcador)
        }
        .padding(.horizontal, 11).frame(height: 32)
        .background(Tono.pantallaAlta, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 7, style: .continuous).strokeBorder(foco ? Tono.luzMedia : Tono.linea, lineWidth: 1))
    }
}

struct EstiloLiso: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { configuration.label.opacity(configuration.isPressed ? 0.7 : 1) }
}

struct Raya: View {
    var body: some View { Rectangle().fill(Tono.linea).frame(height: 1) }
}

struct Fila<Control: View>: View {
    let titulo: String
    var detalle: String? = nil
    @ViewBuilder var control: Control
    var body: some View {
        HStack(alignment: .center, spacing: 16) {
            VStack(alignment: .leading, spacing: 3) {
                Text(titulo).font(Letra.normal(13)).foregroundStyle(Tono.luz)
                if let detalle { Text(detalle).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia) }
            }
            Spacer(minLength: 12)
            control
        }
        .frame(minHeight: 46)
        .overlay(alignment: .bottom) { Raya() }
    }
}

struct Grupo: View {
    let titulo: String
    var body: some View {
        Text(titulo).font(Letra.pixel(13)).foregroundStyle(Tono.luzMedia)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityAddTraits(.isHeader)
    }
}

struct Tecla: View {
    let texto: String
    var body: some View {
        Text(texto).font(texto.count == 1 && !texto.first!.isLetter ? .system(size: 13, weight: .medium) : Letra.media(12)).foregroundStyle(Tono.serigrafia)
            .padding(.horizontal, texto.count > 1 ? 9 : 0)
            .frame(minWidth: 26, minHeight: 26)
            .background(Tono.tecla, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
    }
}
