import AppKit
import GorrionCore

enum Timbre: String, CaseIterable {
    case gorrion, grave, trino, gota, madera, campana, suave, consola

    static func de(_ guardado: String) -> Timbre { Timbre(rawValue: guardado) ?? .gorrion }

    @MainActor var nombre: String {
        switch self {
        case .gorrion: t("Gorrión", "Sparrow")
        case .grave: t("Gorrión grave", "Low sparrow")
        case .trino: t("Trino", "Trill")
        case .gota: t("Gota", "Drop")
        case .madera: t("Madera", "Wood")
        case .campana: t("Campana", "Bell")
        case .suave: t("Suave", "Soft")
        case .consola: t("Consola", "Console")
        }
    }
}

@MainActor
final class Sonido {
    enum Momento: String { case inicio, fin }
    private let momento: Momento
    private var timbre: Timbre?
    private var toma: NSSound?

    init(_ momento: Momento) { self.momento = momento }

    static func ganancia(_ volumen: Double) -> Float { Float(min(1, max(0, volumen * volumen))) }

    static func archivo(_ timbre: Timbre, _ momento: Momento) -> URL? {
        Recursos.url("\(timbre.rawValue)-\(momento.rawValue)", "wav", carpeta: "Sonidos")
    }

    func preparar(_ guardado: String) {
        let nuevo = Timbre.de(guardado)
        guard nuevo != timbre else { return }
        let vieja = toma
        Self.cola.async { vieja?.stop() }
        timbre = nuevo
        toma = Self.archivo(nuevo, momento).flatMap { NSSound(contentsOf: $0, byReference: false) }
    }

    func suena(_ ajustes: AppSettings, salida: Float = 1) {
        guard salida > 0 else { return }
        preparar(ajustes.soundName)
        let volumen = min(1, Self.ganancia(ajustes.soundVolume) / salida)
        // CRÍTICO: arrancar la salida tarda décimas con auriculares Bluetooth; en el hilo principal congela el panel.
        let toma = toma
        Self.cola.async {
            toma?.stop()
            toma?.volume = volumen
            toma?.play()
        }
    }
    private static let cola = DispatchQueue(label: "Gorrion.sonido", qos: .userInteractive)
}

@MainActor
final class Sintonia: NSObject, NSSoundDelegate {
    private var toma: NSSound?

    static func archivo(_ nombre: String) -> URL? { Recursos.url(nombre, "m4a", carpeta: "Sonidos") }

    func suena(_ nombre: String, _ ajustes: AppSettings) {
        if ajustes.sounds { toca(nombre, ajustes) }
    }

    func pia(_ ajustes: AppSettings) { toca("piar", ajustes) }

    private func toca(_ nombre: String, _ ajustes: AppSettings) {
        para()
        toma = Self.archivo(nombre).flatMap { NSSound(contentsOf: $0, byReference: false) }
        toma?.delegate = self
        toma?.volume = min(1, 2 * Sonido.ganancia(ajustes.soundVolume))
        toma?.play()
    }

    func para() {
        toma?.delegate = nil
        toma?.stop()
        toma = nil
    }

    nonisolated func sound(_ sound: NSSound, didFinishPlaying flag: Bool) {
        Task { @MainActor [weak self] in
            if self?.toma === sound {
                sound.delegate = nil
                self?.toma = nil
            }
        }
    }
}
