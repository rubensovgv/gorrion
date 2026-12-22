import SwiftUI
import GorrionCore

struct PantallaModelos: View {
    let modelo: any GorrionModel
    @State private var editando: APIProvider?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Grupo(titulo: t("Locales", "Local")).padding(.bottom, 6)
                ForEach(modelo.models) { FilaModelo(modelo: modelo, info: $0) }
                Grupo(titulo: "API").padding(.top, 30).padding(.bottom, 6)
                ForEach(MotorAPI.todos) { FilaAPI(modelo: modelo, motor: $0, editando: $editando) }
                Fila(titulo: t("Si un modelo falla, usar", "If a model fails, use")) {
                    SelectorLCD(etiqueta: t("Motor de reserva", "Fallback engine"), opciones: reservas, elegido: reserva.wrappedValue.map(Formato.motor), valor: reserva)
                        .disabled(instalados.isEmpty)
                }
                .padding(.top, 18)
                Fila(titulo: t("Si todo falla en local, usar una API", "If everything local fails, use an API")) {
                    InterruptorLCD(activo: porAPI, etiqueta: t("Usar una API si todo falla en local", "Use an API if everything local fails"))
                }
            }
            .padding(.horizontal, 28).padding(.bottom, 28)
        }
        .scrollIndicators(.never)
        .onAppear { modelo.loadAPIKeys() }
    }

    private var instalados: [EngineID] {
        EngineID.localPreference.filter { e in modelo.models.contains { $0.id == e && $0.state == .installed } }
    }
    private var reservas: [(EngineID?, String)] {
        instalados.enumerated().map { i, e in
            (e, i == 0 ? t("\(Formato.motor(e)) (recomendado)", "\(Formato.motor(e)) (recommended)") : Formato.motor(e))
        } + [(nil, t("Ninguno", "None"))]
    }
    private var porAPI: Binding<Bool> { Binding { modelo.settings.rescueWithAPI } set: { modelo.settings.rescueWithAPI = $0 } }
    private var reserva: Binding<EngineID?> {
        Binding {
            let s = modelo.settings
            guard s.fallbackEnabled else { return nil }
            return s.fallbackEngine.flatMap { instalados.contains($0) ? $0 : nil } ?? instalados.first
        } set: { v in
            var s = modelo.settings
            s.fallbackEnabled = v != nil
            if let v { s.fallbackEngine = v }
            modelo.settings = s
        }
    }
}

struct FilaAPI: View {
    let modelo: any GorrionModel
    let motor: MotorAPI
    @Binding var editando: APIProvider?
    @State private var clave = ""

    private var proveedor: APIProvider { motor.id.provider! }
    private var estado: APIKeyState { modelo.apiKeys[proveedor] ?? .missing }
    private var abierta: Bool { editando == proveedor && motor.llevaClave }

    var body: some View {
        VStack(spacing: 0) {
            LineaMotor(modelo: modelo, id: motor.id, nombre: Formato.motor(motor.id), pagina: nil, velocidad: motor.velocidad, precision: motor.precision, usable: estado.sirve, raya: !abierta) {
                if motor.llevaClave && !abierta { accion }
            }
            if abierta { editor }
        }
    }

    @ViewBuilder private var accion: some View {
        switch estado {
        case .missing:
            Button(t("Poner clave", "Add key"), action: abrir).buttonStyle(EstiloLCD())
        case .invalid:
            Text(t("Clave rechazada", "Key rejected")).font(Letra.normal(12)).foregroundStyle(Tono.aviso)
            Button(t("Cambiar clave", "Change key"), action: abrir).buttonStyle(EstiloLCD())
        case .checking:
            Text(t("Comprobando", "Checking")).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia)
        case .unverified, .valid:
            if estado == .unverified { Text(t("Clave sin comprobar", "Key not checked")).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia) }
            Button(action: abrir) { Image(systemName: "key").font(.system(size: 12)) }
                .buttonStyle(EstiloLCD(peso: .mudo)).help(t("Clave", "Key")).accessibilityLabel(t("Clave de \(proveedor.nombre)", "\(proveedor.nombre) key"))
        }
    }

    private var editor: some View {
        HStack(spacing: 8) {
            CampoLCD(marcador: t("Clave de \(proveedor.nombre)", "\(proveedor.nombre) key"), texto: $clave, secreto: true, alEnviar: guardar)
            Button(t("Guardar", "Save"), action: guardar).buttonStyle(EstiloLCD(peso: .principal)).disabled(limpia.isEmpty)
            if estado == .missing {
                Link(t("Crear una", "Create one"), destination: proveedor.paginaClaves).buttonStyle(EstiloLCD(peso: .mudo))
            } else {
                Button(t("Quitar", "Remove")) { modelo.removeAPIKey(for: proveedor); cerrar() }.buttonStyle(EstiloLCD(peso: .mudo))
            }
            Button(action: cerrar) { Image(systemName: "xmark").font(.system(size: 11)) }
                .buttonStyle(EstiloLCD(peso: .mudo)).keyboardShortcut(.cancelAction).accessibilityLabel(t("Cerrar", "Close"))
        }
        .padding(.leading, 27).padding(.bottom, 14)
        .overlay(alignment: .bottom) { Raya() }
    }

    private var limpia: String { clave.trimmingCharacters(in: .whitespacesAndNewlines) }
    private func abrir() { clave = ""; editando = proveedor }
    private func cerrar() { clave = ""; editando = nil }
    private func guardar() {
        let c = limpia
        guard !c.isEmpty else { return }
        cerrar()
        Task { await modelo.setAPIKey(c, for: proveedor) }
    }
}

struct MotorAPI: Identifiable {
    let id: EngineID
    let velocidad: Int
    let precision: Int
    var llevaClave = true

    static let todos = [
        MotorAPI(id: .groqTurbo, velocidad: 5, precision: 3),
        MotorAPI(id: .groqLarge, velocidad: 4, precision: 3, llevaClave: false),
        MotorAPI(id: .openAI, velocidad: 2, precision: 4),
        MotorAPI(id: .gemini, velocidad: 4, precision: 5),
        MotorAPI(id: .elevenLabs, velocidad: 3, precision: 5),
        MotorAPI(id: .deepgram, velocidad: 5, precision: 3),
        MotorAPI(id: .mistral, velocidad: 3, precision: 5),
    ]
}

extension APIKeyState {
    var sirve: Bool { self != .missing && self != .invalid }
}

extension APIProvider {
    var nombre: String {
        switch self {
        case .groq: "Groq"
        case .openAI: "OpenAI"
        case .elevenLabs: "ElevenLabs"
        case .gemini: "Gemini"
        case .deepgram: "Deepgram"
        case .mistral: "Mistral"
        }
    }

    var paginaClaves: URL {
        let u = switch self {
        case .groq: "https://console.groq.com/keys"
        case .openAI: "https://platform.openai.com/api-keys"
        case .elevenLabs: "https://elevenlabs.io/app/settings/api-keys"
        case .gemini: "https://aistudio.google.com/apikey"
        case .deepgram: "https://console.deepgram.com"
        case .mistral: "https://console.mistral.ai/api-keys"
        }
        return URL(string: u)!
    }
}

extension GorrionModel {
    func sirve(_ e: EngineID) -> Bool {
        if let p = e.provider { return (apiKeys[p] ?? .missing).sirve }
        return models.contains { $0.id == e && $0.state == .installed }
    }

    func elegir(_ e: EngineID) {
        var s = settings
        s.engine = e
        if e.isCloud { s.lastAPIEngine = e } else { s.lastLocalEngine = e }
        settings = s
    }
}

struct FilaModelo: View {
    let modelo: any GorrionModel
    let info: ModelInfo

    var body: some View {
        LineaMotor(modelo: modelo, id: info.id, nombre: info.name, pagina: info.pageURL, velocidad: info.speed, precision: info.accuracy, usable: info.state == .installed) {
            switch info.state {
            case .notInstalled:
                boton(t("Descargar \(Formato.tamano(info.sizeBytes))", "Download \(Formato.tamano(info.sizeBytes))")) { modelo.install(info.id) }
            case .foundOnDisk:
                boton(t("Usar el que ya tienes", "Use the one you have")) { modelo.install(info.id) }
            case .downloading(let p):
                HStack(spacing: 10) {
                    BarraPuntos(progreso: p)
                    Text("\(Int(p * 100)) %").font(Letra.pixel(13)).foregroundStyle(Tono.luz).frame(width: 42, alignment: .trailing)
                    Button { modelo.cancelInstall(info.id) } label: { Image(systemName: "xmark").font(.system(size: 11)) }
                        .buttonStyle(EstiloLCD(peso: .mudo)).accessibilityLabel(t("Parar descarga", "Stop download"))
                }
            case .verifying:
                Text(t("Comprobando", "Checking")).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia)
            case .installed:
                Button { modelo.uninstall(info.id) } label: { Image(systemName: "trash").font(.system(size: 12)) }
                    .buttonStyle(EstiloLCD(peso: .mudo)).help(t("Borrar del Mac", "Delete from Mac")).accessibilityLabel(t("Borrar \(info.name)", "Delete \(info.name)"))
            case .failed(let m):
                HStack(spacing: 10) {
                    Text(m).font(Letra.normal(12)).foregroundStyle(Tono.aviso).lineLimit(1).help(m)
                    boton(t("Volver a descargar", "Download again")) { modelo.install(info.id) }
                }
            }
        }
    }

    private func boton(_ t: String, _ a: @escaping () -> Void) -> some View {
        Button(t, action: a).buttonStyle(EstiloLCD())
    }
}

struct LineaMotor<Accion: View>: View {
    let modelo: any GorrionModel
    let id: EngineID
    let nombre: String
    let pagina: URL?
    let velocidad: Int
    let precision: Int
    let usable: Bool
    var raya = true
    @ViewBuilder var accion: Accion

    private var elegido: Bool { modelo.settings.engine == id }

    var body: some View {
        HStack(spacing: 14) {
            Button { modelo.elegir(id) } label: {
                HStack(spacing: 12) {
                    Circle().strokeBorder(elegido ? Tono.naranja : Tono.luzBaja, lineWidth: elegido ? 5 : 1.25).frame(width: 15, height: 15)
                    Text(nombre).font(Letra.normal(14)).foregroundStyle(usable || elegido ? Tono.luz : Tono.luzMedia).lineLimit(1)
                }.contentShape(Rectangle())
            }
            .buttonStyle(EstiloLiso()).disabled(!usable)
            .accessibilityAddTraits(elegido ? .isSelected : [])
            if let pagina {
                Link(destination: pagina) { Image(systemName: "arrow.up.right").font(.system(size: 10, weight: .medium)) }
                    .foregroundStyle(Tono.luzMedia).help(t("Ver en Hugging Face", "View on Hugging Face")).accessibilityLabel(t("Ver \(nombre) en Hugging Face", "View \(nombre) on Hugging Face"))
            }
            Spacer(minLength: 8)
            accion
            medida(t("Velocidad", "Speed"), velocidad)
            medida(t("Precisión", "Accuracy"), precision)
        }
        .frame(height: 50)
        .overlay(alignment: .bottom) { if raya { Raya() } }
    }

    private func medida(_ t: String, _ n: Int) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(t).font(Letra.normal(11)).foregroundStyle(Tono.luzMedia)
            HStack(spacing: 3) {
                ForEach(0..<5) { i in Rectangle().fill(i < n ? Tono.luz : Color(gris: 0.25)).frame(width: 8, height: 4) }
            }
        }
        .frame(width: 58, alignment: .leading)
        .accessibilityElement(children: .ignore).accessibilityLabel(GorrionCore.t("\(t) \(n) de 5", "\(t) \(n) out of 5"))
    }
}

struct BarraPuntos: View {
    let progreso: Double
    var body: some View {
        HStack(spacing: 3) {
            ForEach(0..<16) { i in
                Rectangle().fill(Double(i) / 16 < progreso ? Tono.naranja : Color(gris: 0.25)).frame(width: 4, height: 10)
            }
        }
        .accessibilityLabel(t("Descarga", "Download")).accessibilityValue(t("\(Int(progreso * 100)) por ciento", "\(Int(progreso * 100)) percent"))
    }
}
