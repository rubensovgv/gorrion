import AppKit
import SwiftUI
import GorrionCore

@MainActor
enum Capturas {
    static func hacer(en dir: URL, idioma: InterfaceLanguage, vuelo: Bool, bienvenida: Bool) {
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        Task {
            let modelo = DemoGorrion(language: idioma)
            Acento.seguir(modelo)
            DockDeMuestra.soloSistema = !CommandLine.arguments.contains("--dock")
            let nav = Navegacion()
            let v = NSWindow(contentRect: NSRect(x: -4000, y: -4000, width: 1060, height: 700), styleMask: [.borderless], backing: .buffered, defer: false)
            v.appearance = NSAppearance(named: .aqua)
            v.contentView = NSHostingView(rootView: Aparato(modelo: modelo, nav: nav))
            v.orderBack(nil)
            if vuelo {
                nav.vuelo = .now
                for i in 0..<80 {
                    nav.instanteDeVuelo = Double(i) / 30
                    await foto(v, dir, String(format: "vuelo-%02d", i), espera: 40)
                }
                exit(0)
            }
            if bienvenida {
                let nombre = "Ana", tecleo = 5.3, entra = 7.0
                nav.saludo = Saludo(inicio: .now)
                let args = CommandLine.arguments, tramo = args.firstIndex(of: "--tramo").flatMap { Int(args[$0 + 1]) }
                for i in stride(from: tramo ?? 0, to: Int((entra + Bienvenida.vuelo + VueloInicial.duracion + 0.8) * 30), by: tramo == nil ? 1 : 4) {
                    let s = Double(i) / 30, x = s >= entra ? s - entra : nil
                    if let x {
                        modelo.settings.userName = nombre
                        nav.vuelo = x - Bienvenida.vuelo < VueloInicial.duracion ? .now : nil
                        nav.instanteDeVuelo = x - Bienvenida.vuelo
                        nav.saludo = x > Bienvenida.fin ? nil : Saludo(inicio: .distantPast, salida: .now)
                    }
                    nav.ensayo = EnsayoSaludo(instante: s, salida: x, nombre: String(nombre.prefix(max(0, Int((s - tecleo) / 0.16)))))
                    await foto(v, dir, String(format: "b-%03d", i), espera: 12)
                }
                exit(0)
            }
            for p in Pagina.allCases {
                nav.pagina = p
                nav.entradaAbierta = p == .historial ? modelo.history[1].id : nil
                await foto(v, dir, p.rawValue)
            }
            v.setContentSize(NSSize(width: 1060, height: 920))
            for p in [Pagina.ajustes, .modelos] { nav.pagina = p; await foto(v, dir, "\(p.rawValue)-entero") }
            v.setContentSize(NSSize(width: 940, height: 640))
            nav.pagina = .apariencia; await foto(v, dir, "apariencia-minimo")
            modelo.settings.darkBird = true; await foto(v, dir, "apariencia-negro"); modelo.settings.darkBird = false
            for a in Acento.allCases { modelo.settings.accent = a.rawValue; modelo.settings.hudStyle = "circulo"; await foto(v, dir, "apariencia-\(a.rawValue)") }
            modelo.settings.accent = "naranja"; modelo.settings.hudStyle = "consola"
            nav.pagina = .modelos; await foto(v, dir, "modelos-minimo")
            nav.pagina = .ajustes; modelo.toggleMicrophoneTest(); await foto(v, dir, "ajustes-probando"); modelo.toggleMicrophoneTest()
            nav.pagina = .historial; nav.apartar(modelo.history[0].id) { _ in }; await foto(v, dir, "historial-deshacer"); nav.deshacerBorrado()
            nav.pagina = .historial; nav.entradaAbierta = nil; modelo.togglePlayback(modelo.history[1].id); await foto(v, dir, "historial-sonando"); modelo.togglePlayback(modelo.history[1].id)
            for (i, n) in [(0, "texto"), (3, "sin-texto")] {
                let f = NSWindow(contentRect: NSRect(x: -4000, y: -4000, width: 640, height: 64), styleMask: [.borderless], backing: .buffered, defer: false)
                f.contentView = NSHostingView(rootView: FilaHistorial(modelo: modelo, entrada: modelo.history[i], abierta: false, borrar: {}, alternar: {}, encima: true).padding(.horizontal, 28).background(Tono.pantalla))
                f.orderBack(nil); await foto(f, dir, "historial-encima-\(n)"); f.orderOut(nil)
            }
            modelo.startOrStop(); nav.pagina = .actividad; await foto(v, dir, "actividad-grabando"); await foto(v, dir, "actividad-grabando-2")
            v.orderOut(nil)

            let e = EstadoHUD()
            let h = NSWindow(contentRect: NSRect(x: -4000, y: -4000, width: 340, height: VistaHUD.tamano.height), styleMask: [.borderless], backing: .buffered, defer: false)
            h.isOpaque = false; h.backgroundColor = .clear; h.appearance = NSAppearance(named: .aqua)
            h.contentView = NSHostingView(rootView: VistaHUD(modelo: modelo, estado: e))
            h.orderBack(nil)
            for i in 1...3 { await foto(h, dir, "hud-grabando-\(i)") }
            e.sinSenal = true; await foto(h, dir, "hud-sin-senal"); e.sinSenal = false
            modelo.phase = .starting; e.sinSenal = true; await foto(h, dir, "hud-abriendo-sin-senal"); e.sinSenal = false
            modelo.phase = .transcribing(since: .now, engine: .groqTurbo); await foto(h, dir, "hud-transcribiendo")
            modelo.rescue = .failed; await foto(h, dir, "hud-rescate")
            modelo.phase = .transcribing(since: .now, engine: .whisperTurbo); modelo.rescue = .limit; await foto(h, dir, "hud-limite"); modelo.rescue = nil
            modelo.phase = .idle
            let avisos: [(String, Notice)] = [
                ("listo", .delivered(words: 128, pasted: true, fallback: nil, incomplete: false)),
                ("copiado", .delivered(words: 128, pasted: false, fallback: nil, incomplete: false)),
                ("dudoso", .delivered(words: 128, pasted: true, fallback: nil, incomplete: true)),
                ("dudoso-api", .delivered(words: 128, pasted: true, fallback: .groqTurbo, incomplete: true)),
                ("copiado-api", .delivered(words: 128, pasted: false, fallback: .groqTurbo, incomplete: false)),
                ("otro-motor", .delivered(words: 128, pasted: true, fallback: .groqTurbo, incomplete: false)),
                ("cancelado", .cancelled(entryID: UUID())),
                ("fallo", .failed(entryID: UUID(), message: t("Sin conexión con Groq", "Can't reach Groq"))),
                ("fallo-api", .failed(entryID: UUID(), message: "", api: .groqTurbo)),
                ("diccionario", .addedToDictionary(term: "Kubernetes")),
            ]
            for (n, a) in avisos { e.aviso = a; await foto(h, dir, "hud-\(n)") }
            e.atrasado = true; e.aviso = avisos[1].1; await foto(h, dir, "hud-atrasado")

            h.contentView = NSHostingView(rootView: VistaHUD(modelo: modelo, estado: e).padding(.bottom, 6).background(LinearGradient(colors: [.white, Color(red: 0.3, green: 0.45, blue: 0.6), .black], startPoint: .leading, endPoint: .trailing)))
            h.setContentSize(NSSize(width: 340, height: 72))
            for estilo in EstiloIsla.allCases where estilo != .consola {
                modelo.settings.hudStyle = estilo.rawValue
                let n = "isla-\(estilo.rawValue)"
                e.aviso = nil; e.atrasado = false
                modelo.phase = .recording(since: .now.addingTimeInterval(-12), mode: .toggle); await foto(h, dir, "\(n)-1-graba")
                e.encima = true; await foto(h, dir, "\(n)-2-encima"); e.encima = false
                modelo.phase = .transcribing(since: .now, engine: .groqTurbo); await foto(h, dir, "\(n)-3-transcribe")
                modelo.phase = .idle; e.aviso = avisos[0].1; await foto(h, dir, "\(n)-4-listo")
                e.aviso = avisos.first { $0.0 == "fallo-api" }!.1; await foto(h, dir, "\(n)-5-fallo")
            }
            e.aviso = nil
            modelo.settings.hudStyle = "gorrion"; modelo.settings.darkBird = true
            modelo.phase = .recording(since: .now, mode: .toggle); await foto(h, dir, "isla-gorrion-negro"); e.encima = true; await foto(h, dir, "isla-gorrion-negro-encima"); e.encima = false
            modelo.settings.darkBird = false
            modelo.phase = .recording(since: .now, mode: .toggle); e.sinSenal = true; await foto(h, dir, "isla-texto-sin-senal"); e.sinSenal = false
            modelo.phase = .transcribing(since: .now, engine: .groqTurbo); modelo.rescue = .failed; await foto(h, dir, "isla-texto-rescate"); modelo.rescue = nil
            modelo.phase = .idle
            for i in [4, 6] { e.aviso = avisos[i].1; await foto(h, dir, "isla-texto-\(avisos[i].0)") }
            exit(0)
        }
    }

    private static func foto(_ v: NSWindow, _ dir: URL, _ nombre: String, espera: Int = 450) async {
        try? await Task.sleep(for: .milliseconds(espera))
        guard let c = v.contentView else { return }
        c.layoutSubtreeIfNeeded()
        let t = c.bounds.size
        guard let r = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(t.width * 2), pixelsHigh: Int(t.height * 2), bitsPerSample: 8, samplesPerPixel: 4,
                                       hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0) else { return }
        r.size = t
        c.cacheDisplay(in: c.bounds, to: r)
        try? r.representation(using: .png, properties: [:])?.write(to: dir.appendingPathComponent(nombre + ".png"))
    }
}
