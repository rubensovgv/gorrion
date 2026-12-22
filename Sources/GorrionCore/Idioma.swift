import Foundation
import Synchronization

public enum InterfaceLanguage: String, Codable, CaseIterable, Sendable {
    case system, es, en
}

public enum Idioma {
    private static let ingles = Mutex(delSistemaEsIngles)

    private static var delSistemaEsIngles: Bool {
        !(Locale.preferredLanguages.first ?? "es").lowercased().hasPrefix("es")
    }

    public static var esIngles: Bool { ingles.withLock { $0 } }
    public static var locale: Locale { Locale(identifier: esIngles ? "en_GB" : "es_ES") }

    public static func usar(_ idioma: InterfaceLanguage) {
        let valor = switch idioma {
        case .system: delSistemaEsIngles
        case .es: false
        case .en: true
        }
        ingles.withLock { $0 = valor }
    }
}

public func t(_ es: String, _ en: String) -> String { Idioma.esIngles ? en : es }
