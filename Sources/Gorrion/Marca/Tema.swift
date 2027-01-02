import SwiftUI
import CoreText
import GorrionCore

enum Tono {
    static let carcasa = Color(gris: 0.905)
    static let carcasaClara = Color(gris: 0.965)
    static let tecla = Color(gris: 0.945)
    static let teclaHundida = Color(gris: 0.865)
    static let junta = Color(gris: 0.13)
    static let serigrafia = Color(gris: 0.12)
    static let serigrafiaSuave = Color(gris: 0.38)
    static let rejilla = Color(gris: 0.70)

    static let pantalla = Color(gris: 0.045)
    static let pantallaAlta = Color(gris: 0.105)
    static let pantallaActiva = Color(gris: 0.16)
    static let punto = Color(gris: 0.17)
    static let trama = Color(gris: 0.075)
    static let linea = Color(gris: 0.17)
    static let luz = Color(gris: 0.955)
    static let luzMedia = Color(gris: 0.62)
    static let luzBaja = Color(gris: 0.55)

    @MainActor static var naranja: Color { Acento.actual.color }
    static let sobreNaranja = Color(gris: 0.05)
    /// Los avisos se quedan en naranja: un fallo escrito en verde parecería un acierto.
    static let aviso = Acento.naranja.color
}

enum Acento: String, CaseIterable {
    case naranja, ambar, verde, turquesa, azul, violeta, rosa

    static func de(_ s: String) -> Acento { Acento(rawValue: s) ?? .naranja }

    private var rgb: (Double, Double, Double) {
        switch self {
        case .naranja: (1, 0.353, 0.09)
        case .ambar: (1, 0.72, 0.05)
        case .verde: (0.2, 0.8, 0.4)
        case .turquesa: (0.1, 0.78, 0.78)
        case .azul: (0.27, 0.58, 1)
        case .violeta: (0.64, 0.5, 1)
        case .rosa: (1, 0.44, 0.68)
        }
    }
    var color: Color { Color(red: rgb.0, green: rgb.1, blue: rgb.2) }
    var nsColor: NSColor { NSColor(srgbRed: rgb.0, green: rgb.1, blue: rgb.2, alpha: 1) }

    var nombre: String {
        switch self {
        case .naranja: t("Naranja", "Orange")
        case .ambar: t("Ámbar", "Amber")
        case .verde: t("Verde", "Green")
        case .turquesa: t("Turquesa", "Teal")
        case .azul: t("Azul", "Blue")
        case .violeta: t("Violeta", "Violet")
        case .rosa: t("Rosa", "Pink")
        }
    }

    @MainActor private static let elegido = Elegido()
    @MainActor static var actual: Acento { elegido.acento }
    @MainActor static func seguir(_ modelo: any GorrionModel) { elegido.seguir(modelo) }

    @MainActor @Observable
    fileprivate final class Elegido {
        var acento = Acento.naranja
        @ObservationIgnored weak var modelo: (any GorrionModel)?
        @ObservationIgnored private var generacion = 0

        func seguir(_ modelo: any GorrionModel) {
            self.modelo = modelo
            generacion += 1
            leer(generacion)
        }

        private func leer(_ n: Int) {
            guard n == generacion, let modelo else { return }
            let a = withObservationTracking { Acento.de(modelo.settings.accent) } onChange: { [weak self] in
                Task { @MainActor in self?.leer(n) }
            }
            if a != acento { acento = a }
        }
    }
}

extension Color {
    init(gris: Double) { self.init(red: gris, green: gris, blue: gris) }
}

enum Letra {
    static func fina(_ t: CGFloat) -> Font { .custom("Geist-Light", fixedSize: t) }
    static func normal(_ t: CGFloat) -> Font { .custom("Geist-Regular", fixedSize: t) }
    static func media(_ t: CGFloat) -> Font { .custom("Geist-Medium", fixedSize: t) }
    static func puntos(_ t: CGFloat) -> Font { .custom("GeistPixel-Circle", fixedSize: t) }
    static func pixel(_ t: CGFloat) -> Font { .custom("GeistPixel-Square", fixedSize: t) }

    static func registrar() {
        for ext in ["ttf"] {
            let urls = Recursos.bundle.urls(forResourcesWithExtension: ext, subdirectory: "Resources/Fonts")
                ?? Recursos.bundle.urls(forResourcesWithExtension: ext, subdirectory: "Fonts") ?? []
            CTFontManagerRegisterFontURLs(urls as CFArray, .process, true, nil)
        }
    }
}

enum Recursos {
    static let bundle: Bundle = {
        let nombre = "Gorrion_Gorrion.bundle"
        let sitios = [Bundle.main.resourceURL, Bundle.main.bundleURL, Bundle.main.executableURL?.deletingLastPathComponent(), Bundle(for: Sonido.self).resourceURL]
        for sitio in sitios.compactMap({ $0 }) {
            if let b = Bundle(url: sitio.appendingPathComponent(nombre)) { return b }
        }
        return Bundle.main
    }()

    static func url(_ nombre: String, _ ext: String, carpeta: String) -> URL? {
        bundle.url(forResource: nombre, withExtension: ext, subdirectory: "Resources/\(carpeta)")
            ?? bundle.url(forResource: nombre, withExtension: ext, subdirectory: carpeta)
    }

    @MainActor private static var cache: [String: NSImage] = [:]
    @MainActor private static var barraCache: NSImage?
    @MainActor static func imagen(_ nombre: String) -> NSImage {
        if let i = cache[nombre] { return i }
        let i = url(nombre, "png", carpeta: "Ave").flatMap { NSImage(contentsOf: $0) } ?? NSImage()
        cache[nombre] = i
        return i
    }

    @MainActor static func iconoBarra() -> NSImage {
        if let barraCache { return barraCache }
        guard let original = url("tinta", "png", carpeta: "Ave").flatMap({ NSImage(contentsOf: $0) }) else {
            return NSImage()
        }
        let alto: CGFloat = 18
        let ancho = max(1, (original.size.width / max(original.size.height, 1) * alto).rounded())
        let miniatura = NSImage(size: NSSize(width: ancho, height: alto))
        miniatura.lockFocus()
        NSGraphicsContext.current?.imageInterpolation = .high
        original.draw(in: NSRect(x: 0, y: 0, width: ancho, height: alto), from: .zero, operation: .copy, fraction: 1)
        miniatura.unlockFocus()
        barraCache = miniatura
        return miniatura
    }

    @MainActor static func limpiarVentana() {
        for clave in ["escritorio", "escritorio-claro", "marca", "marca-medio", "marca-abierto"] {
            cache.removeValue(forKey: clave)
        }
    }
}
