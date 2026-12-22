import AppKit
import Carbon.HIToolbox
import GorrionCore

enum Formato {
    static var es: Locale { Idioma.locale }

    static var creditos: String {
        let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String
        return "SOV VENTURES © 2026" + (version.map { " v\($0)" } ?? "")
    }

    static func numero(_ n: Int) -> String {
        n.formatted(.number.locale(es).grouping(.automatic))
    }

    static func reloj(_ s: TimeInterval) -> String {
        let t = max(0, Int(s))
        return t >= 3600
            ? String(format: "%d:%02d:%02d", t / 3600, t / 60 % 60, t % 60)
            : String(format: "%d:%02d", t / 60, t % 60)
    }

    static func tiempo(_ s: TimeInterval) -> String {
        let m = Int((s / 60).rounded())
        if m < 60 { return "\(m) min" }
        if m >= 600 { return "\(numero(Int((Double(m) / 60).rounded()))) h" }
        return m % 60 == 0 ? "\(m / 60) h" : "\(m / 60) h \(m % 60) min"
    }

    static func tamano(_ b: Int64) -> String {
        let mb = Double(b) / 1_000_000
        return mb >= 1000
            ? (mb / 1000).formatted(.number.precision(.fractionLength(1)).locale(es)) + " GB"
            : "\(Int(mb.rounded())) MB"
    }

    static func palabras(_ n: Int) -> String { n == 1 ? t("1 palabra", "1 word") : t("\(numero(n)) palabras", "\(numero(n)) words") }

    static func dia(_ d: Date) -> String {
        let c = Calendar.current
        if c.isDateInToday(d) { return t("Hoy", "Today") }
        if c.isDateInYesterday(d) { return t("Ayer", "Yesterday") }
        return d.formatted(.dateTime.weekday(.wide).day().month(.wide).locale(es)).primeraMayuscula
    }

    static func hora(_ d: Date) -> String {
        d.formatted(.dateTime.hour(.twoDigits(amPM: .omitted)).minute(.twoDigits).locale(es))
    }

    static func motor(_ e: EngineID?) -> String {
        switch e {
        case .groqTurbo: "Groq Turbo"
        case .groqLarge: "Groq Large"
        case .openAI: "OpenAI Transcribe"
        case .elevenLabs: "ElevenLabs Scribe"
        case .gemini: "Gemini Transcribe"
        case .deepgram: "Deepgram Nova"
        case .mistral: "Mistral Voxtral"
        case .parakeetV3: "Parakeet V3"
        case .whisperTurbo: "Whisper Large V3 Turbo"
        case .whisperLarge: "Whisper Large V3"
        case .whisperSmall: "Whisper Small"
        case .whisperBase: "Whisper Base"
        case nil: t("Sin motor", "No engine")
        }
    }

    static func teclas(_ s: Shortcut) -> [String] {
        let m = NSEvent.ModifierFlags(rawValue: s.modifiers)
        if let k = s.keyCode, let lado = modificadorSuelto[k] { return [lado] }
        var r: [String] = []
        if m.contains(.function), s.keyCode == nil { r.append("fn") }
        if m.contains(.control) { r.append("⌃") }
        if m.contains(.option) { r.append("⌥") }
        if m.contains(.shift) { r.append("⇧") }
        if m.contains(.command) { r.append("⌘") }
        if let k = s.keyCode { r.append(tecla(k)) }
        return r
    }

    static var modificadorSuelto: [UInt16: String] { [
        54: t("⌘ derecho", "Right ⌘"), 55: t("⌘ izquierdo", "Left ⌘"), 61: t("⌥ derecho", "Right ⌥"), 58: t("⌥ izquierdo", "Left ⌥"),
        62: t("⌃ derecho", "Right ⌃"), 59: t("⌃ izquierdo", "Left ⌃"), 60: t("⇧ derecho", "Right ⇧"), 56: t("⇧ izquierdo", "Left ⇧"), 63: "fn",
    ] }

    private static var especiales: [Int: String] { [
        kVK_Space: t("Espacio", "Space"), kVK_Escape: "Esc", kVK_Return: "↩", kVK_Tab: "⇥", kVK_Delete: "⌫",
        kVK_ForwardDelete: "⌦", kVK_LeftArrow: "←", kVK_RightArrow: "→", kVK_UpArrow: "↑", kVK_DownArrow: "↓",
        kVK_F1: "F1", kVK_F2: "F2", kVK_F3: "F3", kVK_F4: "F4", kVK_F5: "F5", kVK_F6: "F6", kVK_F7: "F7",
        kVK_F8: "F8", kVK_F9: "F9", kVK_F10: "F10", kVK_F11: "F11", kVK_F12: "F12", kVK_F13: "F13",
        kVK_F14: "F14", kVK_F15: "F15", kVK_F16: "F16", kVK_F17: "F17", kVK_F18: "F18", kVK_F19: "F19",
        kVK_Home: t("Inicio", "Home"), kVK_End: t("Fin", "End"), kVK_PageUp: t("Re Pág", "Page Up"), kVK_PageDown: t("Av Pág", "Page Down"),
    ] }

    private static func tecla(_ k: UInt16) -> String {
        if let e = especiales[Int(k)] { return e }
        guard let fuente = TISCopyCurrentKeyboardLayoutInputSource()?.takeRetainedValue(),
              let ptr = TISGetInputSourceProperty(fuente, kTISPropertyUnicodeKeyLayoutData) else { return t("Tecla \(k)", "Key \(k)") }
        let datos = Unmanaged<CFData>.fromOpaque(ptr).takeUnretainedValue() as Data
        var muerta: UInt32 = 0
        var largo = 0
        var chars = [UniChar](repeating: 0, count: 4)
        datos.withUnsafeBytes { b in
            guard let base = b.bindMemory(to: UCKeyboardLayout.self).baseAddress else { return }
            _ = UCKeyTranslate(base, k, UInt16(kUCKeyActionDisplay), 0, UInt32(LMGetKbdType()),
                               OptionBits(kUCKeyTranslateNoDeadKeysMask), &muerta, 4, &largo, &chars)
        }
        let t = String(utf16CodeUnits: chars, count: largo).uppercased()
        return t.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? GorrionCore.t("Tecla \(k)", "Key \(k)") : t
    }
}

extension String {
    var primeraMayuscula: String { prefix(1).uppercased() + dropFirst() }
}
