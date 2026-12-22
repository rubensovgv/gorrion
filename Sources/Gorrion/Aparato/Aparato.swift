import SwiftUI
import GorrionCore

enum Pagina: String, CaseIterable, Identifiable {
    case actividad, historial, diccionario, modelos, atajos, apariencia, ajustes
    var id: String { rawValue }
    var titulo: String {
        switch self {
        case .actividad: t("Actividad", "Activity")
        case .historial: t("Historial", "History")
        case .diccionario: t("Diccionario", "Dictionary")
        case .modelos: t("Modelos", "Models")
        case .atajos: t("Atajos", "Shortcuts")
        case .apariencia: t("Apariencia", "Appearance")
        case .ajustes: t("Ajustes", "Settings")
        }
    }
}

@MainActor @Observable
final class Navegacion {
    var pagina: Pagina = .actividad
    var entradaAbierta: UUID?
    private(set) var borrando: UUID?
    @ObservationIgnored private var plazo: Task<Void, Never>?
    @ObservationIgnored private var borrar: ((UUID) -> Void)?

    func apartar(_ id: UUID, borrar: @escaping (UUID) -> Void) {
        confirmarBorrado()
        borrando = id
        self.borrar = borrar
        plazo = Task { [weak self] in
            try? await Task.sleep(for: .seconds(6))
            if !Task.isCancelled { self?.confirmarBorrado() }
        }
    }
    func deshacerBorrado() { plazo?.cancel(); borrando = nil }
    func confirmarBorrado() {
        plazo?.cancel()
        guard let id = borrando else { return }
        borrar?(id)
        borrando = nil
    }

    var vuelo: Date?
    var instanteDeVuelo: Double?
    var saludo: Saludo?
    var ensayo: EnsayoSaludo?
    @ObservationIgnored let sintonia = Sintonia()
    private(set) var pios = 0

    func piar(_ modelo: any GorrionModel) {
        pios += 1
        if modelo.phase == .idle, !modelo.testingMicrophone { sintonia.pia(modelo.settings) }
    }
}

struct Aparato: View {
    let modelo: any GorrionModel
    @Bindable var nav: Navegacion
    private var esperando: Bool { nav.saludo != nil && nav.saludo?.salida == nil }

    var body: some View {
        HStack(spacing: 20) {
            PanelIzquierdo(modelo: modelo, nav: nav).frame(width: 216)
            Pantalla(modelo: modelo, nav: nav)
        }
        .id(modelo.settings.interfaceLanguage)
        .padding(EdgeInsets(top: 16, leading: 20, bottom: 16, trailing: 16))
        .frame(minWidth: 940, minHeight: 640)
        .background(Tono.carcasa)
        .disabled(esperando).accessibilityHidden(esperando)
        .overlay { if nav.saludo != nil { Bienvenida(modelo: modelo, nav: nav) } }
        .onChange(of: modelo.phase == .idle) { _, libre in if !libre { nav.sintonia.para() } }
        .focusEffectDisabled()
        .ignoresSafeArea()
        .preferredColorScheme(.light)
    }
}

struct PanelIzquierdo: View {
    let modelo: any GorrionModel
    @Bindable var nav: Navegacion

    private var grabando: Bool { if case .recording = modelo.phase { true } else { false } }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Button { nav.piar(modelo) } label: {
                    AveMarca(medidor: modelo.meter, escucha: modelo.testingMicrophone, pios: nav.pios).frame(height: 52).contentShape(Rectangle())
                }
                .buttonStyle(EstiloLiso())
                .accessibilityLabel(t("Que píe el gorrión", "Make the sparrow chirp"))
                Text("gorrión").font(Letra.fina(28)).kerning(-0.8).foregroundStyle(Tono.serigrafia)
            }
            .padding(.top, 30).padding(.bottom, 18)

            BloqueTeclas {
                VStack(spacing: Junta.grosor) {
                    ForEach(Pagina.allCases) { p in
                        Button { nav.pagina = p } label: {
                            HStack {
                                Text(p.titulo).font(Letra.normal(13)).foregroundStyle(Tono.serigrafia)
                                Spacer()
                                Led(encendido: nav.pagina == p)
                            }.padding(.horizontal, 14)
                        }
                        .buttonStyle(EstiloTecla(hundida: nav.pagina == p))
                        .frame(height: 40)
                        .keyboardShortcut(KeyEquivalent(Character("\(Pagina.allCases.firstIndex(of: p)! + 1)")), modifiers: .command)
                        .accessibilityAddTraits(nav.pagina == p ? .isSelected : [])
                    }
                }
            }

            RejillaAltavoz(medidor: modelo.meter, grabando: grabando)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .padding(.vertical, 18)

            SelectorMotor(modelo: modelo).padding(.bottom, 14)
            Transporte(modelo: modelo, grabando: grabando)
        }
    }
}

struct AveMarca: View {
    let medidor: any AudioMeter
    let escucha: Bool
    var pios = 0
    @State private var canto: String?
    @Environment(\.accessibilityReduceMotion) private var quieto
    @Environment(\.controlActiveState) private var ventana
    @State private var cuadro = "marca"

    var body: some View {
        Group {
            if escucha && !quieto {
                Pico(medidor: medidor, activo: true) { imagen(["marca", "marca-medio", "marca-abierto"][$0]) }
            } else { imagen(canto ?? cuadro) }
        }
            .accessibilityHidden(true)
            .task(id: pios) {
                guard pios > 0, !quieto else { return }
                for _ in 0..<3 {
                    for (c, ms) in [("marca-medio", 25), ("marca-abierto", 90), ("marca-medio", 30), ("marca", 25)] {
                        canto = c
                        try? await Task.sleep(for: .milliseconds(ms))
                        guard !Task.isCancelled else { return }
                    }
                }
                canto = nil
            }
            .task(id: quieto || escucha || ventana == .inactive) {
                cuadro = "marca"
                guard !quieto, !escucha, ventana != .inactive else { return }
                while !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(.random(in: 5...14)))
                    for _ in 0..<Int.random(in: 1...3) {
                        for (c, ms) in [("marca-medio", 50), ("marca-abierto", 110), ("marca-medio", 50), ("marca", 90)] {
                            guard !Task.isCancelled else { return }
                            cuadro = c
                            try? await Task.sleep(for: .milliseconds(ms))
                        }
                    }
                }
            }
    }

    private func imagen(_ n: String) -> some View {
        Image(nsImage: Recursos.imagen(n)).resizable().interpolation(.high).scaledToFit()
    }
}

struct SelectorMotor: View {
    let modelo: any GorrionModel
    private var enNube: Bool { modelo.settings.engine.isCloud }
    private var mejorLocal: EngineID? {
        let puestos = modelo.models.filter { $0.state == .installed }.map(\.id)
        if let f = modelo.settings.lastLocalEngine ?? modelo.settings.fallbackEngine, puestos.contains(f) { return f }
        return EngineID.localPreference.first { puestos.contains($0) }
    }

    var body: some View {
        HStack {
            rotulo("Local", activo: !enNube)
            Spacer()
            Button(action: alternar) {
                ZStack(alignment: enNube ? .trailing : .leading) {
                    RoundedRectangle(cornerRadius: 7, style: .continuous).fill(Tono.junta).frame(width: 74, height: 26)
                    RoundedRectangle(cornerRadius: 5, style: .continuous).fill(Tono.tecla).frame(width: 34, height: 20)
                        .overlay { HStack(spacing: 3) { ForEach(0..<3) { _ in Rectangle().fill(Tono.rejilla).frame(width: 1, height: 9) } } }
                        .padding(3)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(enNube && mejorLocal == nil)
            .animation(.easeOut(duration: 0.16), value: enNube)
            .accessibilityLabel(t("Motor", "Engine")).accessibilityValue(enNube ? "API" : "Local")
            Spacer()
            rotulo("API", activo: enNube)
        }
    }

    private func rotulo(_ t: String, activo: Bool) -> some View {
        Text(t).font(Letra.media(12)).foregroundStyle(activo ? Tono.serigrafia : Tono.serigrafiaSuave)
            .frame(width: 44, alignment: t == "Local" ? .leading : .trailing)
    }

    private func alternar() {
        if !enNube { modelo.elegir(modelo.settings.lastAPIEngine) } else if let l = mejorLocal { modelo.elegir(l) }
    }
}

struct Transporte: View {
    let modelo: any GorrionModel
    let grabando: Bool
    private var trabajando: Bool { if case .transcribing = modelo.phase { true } else { false } }

    var body: some View {
        BloqueTeclas {
            HStack(spacing: Junta.grosor) {
                Button { modelo.startOrStop() } label: {
                    Group {
                        if grabando {
                            RoundedRectangle(cornerRadius: 3).fill(Tono.serigrafia).frame(width: 18, height: 18)
                        } else {
                            Circle().fill(Tono.naranja).frame(width: 22, height: 22)
                        }
                    }
                }
                .buttonStyle(EstiloTecla(hundida: grabando))
                .help(grabando ? t("Terminar", "Finish") : t("Grabar", "Record"))
                .accessibilityLabel(grabando ? t("Terminar y transcribir", "Finish and transcribe") : t("Grabar", "Record"))

                VStack(spacing: Junta.grosor) {
                    Button { modelo.copyLast() } label: {
                        Image(systemName: "doc.on.doc").font(.system(size: 13)).foregroundStyle(Tono.serigrafia)
                    }
                    .buttonStyle(EstiloTecla())
                    .disabled(!modelo.history.contains { !$0.text.isEmpty })
                    .help(t("Copiar la última", "Copy last")).accessibilityLabel(t("Copiar la última transcripción", "Copy last transcription"))

                    Button { modelo.cancel() } label: {
                        Image(systemName: "xmark").font(.system(size: 13, weight: .medium)).foregroundStyle(Tono.serigrafia)
                    }
                    .buttonStyle(EstiloTecla())
                    .disabled(!grabando && !trabajando)
                    .help(t("Cancelar", "Cancel")).accessibilityLabel(t("Cancelar", "Cancel"))
                }
                .frame(width: 84)
            }
        }
        .frame(height: 84)
    }
}

struct Pantalla: View {
    let modelo: any GorrionModel
    @Bindable var nav: Navegacion
    @Environment(\.accessibilityReduceMotion) private var quieto
    private var titulo: String {
        let n = modelo.settings.userName
        return nav.pagina == .actividad && !n.isEmpty ? Nombre.saludo(n) : nav.pagina.titulo
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline) {
                Text(titulo).font(Letra.pixel(22)).foregroundStyle(Tono.luz).lineLimit(1).accessibilityAddTraits(.isHeader)
                Spacer()
                EstadoLCD(modelo: modelo)
            }
            .padding(.horizontal, 28).padding(.top, 24).padding(.bottom, 18)

            Group {
                switch nav.pagina {
                case .actividad: PantallaActividad(modelo: modelo, nav: nav)
                case .historial: PantallaHistorial(modelo: modelo, nav: nav)
                case .diccionario: PantallaDiccionario(modelo: modelo)
                case .modelos: PantallaModelos(modelo: modelo)
                case .atajos: PantallaAtajos(modelo: modelo)
                case .apariencia: PantallaApariencia(modelo: modelo)
                case .ajustes: PantallaAjustes(modelo: modelo)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        .background { ZStack { Tono.pantalla; TramaLCD() } }
        .overlay {
            if let v = nav.vuelo, modelo.phase == .idle, !quieto, nav.saludo == nil || nav.saludo?.salida != nil { VueloInicial(inicio: v, instante: nav.instanteDeVuelo) { nav.vuelo = nil } }
        }
        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(.black, lineWidth: 2))
        .padding(1.5)
        .background(Tono.carcasaClara, in: RoundedRectangle(cornerRadius: 19.5, style: .continuous))
        .environment(\.colorScheme, .dark)
    }
}

struct EstadoLCD: View {
    let modelo: any GorrionModel
    var body: some View {
        HStack(spacing: 8) {
            switch modelo.phase {
            case .idle:
                Text(Formato.motor(modelo.settings.engine)).foregroundStyle(Tono.luzMedia)
            case .starting:
                Text(t("Abriendo micro", "Opening mic")).foregroundStyle(Tono.luzMedia)
            case .recording(let desde, _):
                Circle().fill(Tono.naranja).frame(width: 7, height: 7)
                TimelineView(.periodic(from: desde, by: 1)) { Text(Formato.reloj($0.date.timeIntervalSince(desde))).foregroundStyle(Tono.luz) }
            case .transcribing(_, let motor):
                Text(t("Transcribiendo con \(Formato.motor(motor))", "Transcribing with \(Formato.motor(motor))")).foregroundStyle(Tono.luz)
            }
        }
        .font(Letra.pixel(13)).monospacedDigit()
    }
}
