import SwiftUI
import GorrionCore

struct PantallaAjustes: View {
    let modelo: any GorrionModel
    @State private var muestra = (Sonido(.inicio), Sonido(.fin))
    @State private var muestraFin: Task<Void, Never>?
    @State private var nombre = ""

    private func valor<V>(_ k: WritableKeyPath<AppSettings, V>) -> Binding<V> {
        Binding { modelo.settings[keyPath: k] } set: { var s = modelo.settings; s[keyPath: k] = $0; modelo.settings = s }
    }

    private var ausente: Bool {
        modelo.settings.microphoneID.map { id in !modelo.microphones.contains { $0.id == id } } ?? false
    }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                Grupo(titulo: t("Voz", "Voice"))
                Fila(titulo: t("Micrófono", "Microphone")) {
                    SelectorLCD(etiqueta: t("Micrófono", "Microphone"), opciones: [(nil, t("El del sistema", "System default"))] + modelo.microphones.map { (Optional($0.id), $0.name) }, elegido: ausente ? t("No conectado", "Not connected") : nil, valor: valor(\.microphoneID))
                }
                Fila(titulo: t("Probar el micrófono", "Test microphone")) {
                    HStack(spacing: 16) {
                        if modelo.testingMicrophone { OndaHUD(medidor: modelo.meter, alto: 28).frame(width: 220).accessibilityHidden(true) }
                        Button(modelo.testingMicrophone ? t("Parar", "Stop") : t("Probar", "Test")) { modelo.toggleMicrophoneTest() }
                            .buttonStyle(EstiloLCD()).fixedSize()
                    }
                }
                Fila(titulo: t("Micro siempre listo", "Mic always ready")) {
                    InterruptorLCD(activo: valor(\.alwaysReady), etiqueta: t("Micro siempre listo", "Mic always ready"))
                }
                Fila(titulo: t("Idioma en que dictas", "Dictation language")) {
                    SelectorLCD(etiqueta: t("Idioma en que dictas", "Dictation language"), opciones: [("es", t("Español", "Spanish")), ("en", t("Inglés", "English")), ("it", t("Italiano", "Italian")), ("pt", t("Portugués", "Portuguese")), ("fr", t("Francés", "French")), ("de", t("Alemán", "German")), (nil, t("Detectar solo", "Detect automatically"))], valor: valor(\.language))
                }
                Fila(titulo: t("Música y vídeos al dictar", "Music and video while dictating")) {
                    SelectorLCD(etiqueta: t("Música y vídeos al dictar", "Music and video while dictating"), opciones: [(.keep, t("Seguir igual", "Keep playing")), (.lower, t("Bajar", "Lower")), (.mute, t("Silenciar", "Mute"))], valor: valor(\.backgroundAudio))
                }
                Fila(titulo: t("Sonido al empezar y terminar", "Sound on start and finish")) {
                    HStack(spacing: 16) {
                        if modelo.settings.sounds {
                            SelectorLCD(etiqueta: t("Tipo de sonido", "Sound type"), opciones: Timbre.allCases.map { ($0.rawValue, $0.nombre) }, elegido: Timbre.de(modelo.settings.soundName).nombre, valor: valor(\.soundName))
                                .onChange(of: modelo.settings.soundName) { probarSonido() }
                            VolumenLCD(valor: valor(\.soundVolume), etiqueta: t("Volumen del sonido", "Sound volume")) { muestra.0.suena(modelo.settings) }
                        }
                        InterruptorLCD(activo: valor(\.sounds), etiqueta: t("Sonido al empezar y terminar", "Sound on start and finish"))
                    }
                }

                Grupo(titulo: t("Texto", "Text")).padding(.top, 28)
                interruptor(t("Pegar al terminar", "Paste when done"), \.autoPaste)
                interruptor(t("Quitar muletillas", "Remove filler words"), \.removeFillers)
                interruptor(t("Añadir un espacio al final", "Add a trailing space"), \.trailingSpace)

                Grupo(titulo: "App").padding(.top, 28)
                Fila(titulo: t("Tu nombre", "Your name")) {
                    CampoLCD(marcador: t("Tu nombre", "Your name"), texto: $nombre, alEnviar: guardarNombre).frame(width: 200)
                        .onChange(of: nombre) { guardarNombre() }
                }
                Fila(titulo: t("Idioma de la app", "App language")) {
                    SelectorLCD(etiqueta: t("Idioma de la app", "App language"), opciones: [(.system, t("El del sistema", "System default")), (.es, "Español"), (.en, "English")], valor: valor(\.interfaceLanguage))
                }
                interruptor(t("Abrir al iniciar sesión", "Open at login"), \.launchAtLogin)
                Fila(titulo: t("Dictados que se guardan", "Dictations to keep")) {
                    SelectorLCD(etiqueta: t("Dictados que se guardan", "Dictations to keep"), opciones: [10, 15, 20, 50, 100].map { ($0, "\($0)") }, valor: valor(\.historyLimit))
                }
                permiso(t("Permiso de micrófono", "Microphone access"), modelo.microphonePermission) { Task { await modelo.requestMicrophone() } }
                permiso(t("Permiso para pegar en otras apps", "Access to paste into other apps"), modelo.accessibilityPermission) { modelo.requestAccessibility() }
                Text(Formato.creditos).font(Letra.normal(11)).foregroundStyle(Tono.luzMedia)
                    .padding(.top, 28).padding(.bottom, 8)
            }
            .padding(.horizontal, 28).padding(.bottom, 28)
        }
        .scrollIndicators(.never)
        .onAppear { nombre = modelo.settings.userName; modelo.refreshPermissions() }
        .onDisappear { if modelo.testingMicrophone { modelo.toggleMicrophoneTest() } }
    }

    private func guardarNombre() {
        if nombre.count > Nombre.maximo { nombre = String(nombre.prefix(Nombre.maximo)) }
        let n = Nombre.limpio(nombre)
        if n != modelo.settings.userName { modelo.settings.userName = n }
    }

    private func probarSonido() {
        muestraFin?.cancel()
        muestra.0.suena(modelo.settings)
        muestraFin = Task {
            try? await Task.sleep(for: .milliseconds(700))
            if !Task.isCancelled { muestra.1.suena(modelo.settings) }
        }
    }

    private func interruptor(_ t: String, _ k: WritableKeyPath<AppSettings, Bool>) -> some View {
        Fila(titulo: t) { InterruptorLCD(activo: valor(k), etiqueta: t) }
    }

    private func permiso(_ titulo: String, _ p: PermissionState, _ a: @escaping () -> Void) -> some View {
        Fila(titulo: titulo) {
            if p == .granted {
                Text(t("Concedido", "Granted")).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia)
            } else {
                Button(t("Permitir", "Allow"), action: a).buttonStyle(EstiloLCD(peso: .principal))
            }
        }
    }
}
