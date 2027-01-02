import AppKit
import SwiftUI
import GorrionCore

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    private let args: [String]
    private var modelo: (any GorrionModel)!
    private var vivo: LiveGorrion?
    private var hud: ControlHUD?
    private var menu: MenuBarra?
    private var ventana: NSWindow?
    private var vueloMostrado = false
    private var idiomaMenu: InterfaceLanguage?
    private let nav = Navegacion()

    init(args: [String]) { self.args = args }

    func applicationDidFinishLaunching(_ n: Notification) {
        Letra.registrar()
        if let i = args.firstIndex(of: "--capturas"), i + 1 < args.count {
            Capturas.hacer(en: URL(fileURLWithPath: args[i + 1]), idioma: args.contains("--ingles") ? .en : .es, vuelo: args.contains("--vuelo"), bienvenida: args.contains("--bienvenida"))
            return
        }
        if args.contains("--demo") {
            modelo = DemoGorrion()
        } else {
            if yaAbierta() { NSApp.terminate(nil); return }
            do {
                let g = try LiveGorrion()
                vivo = g; modelo = g
            } catch {
                let a = NSAlert()
                a.messageText = t("Gorrión no puede abrir sus datos", "Gorrión can't open its data")
                a.informativeText = error.localizedDescription
                a.runModal(); NSApp.terminate(nil); return
            }
        }
        Saludo.darPorVistaSiYaSeUso(modelo)
        Acento.seguir(modelo)
        ponerMenuPrincipal()
        hud = ControlHUD(modelo: modelo) { [weak self] id in self?.nav.entradaAbierta = id; self?.abrir(.historial) }
        menu = MenuBarra(modelo: modelo) { [weak self] p in self?.abrir(p) }
        let inicioDeSesion = NSAppleEventManager.shared().currentAppleEvent?.paramDescriptor(forKeyword: keyAEPropData)?.enumCodeValue == keyAELaunchedAsLogInItem
        vivo?.start(preload: !inicioDeSesion)
        if inicioDeSesion { NSApp.setActivationPolicy(.accessory) } else { abrir(nil, activando: false) }
    }

    private func yaAbierta() -> Bool {
        guard let id = Bundle.main.bundleIdentifier,
              let otra = NSRunningApplication.runningApplications(withBundleIdentifier: id).first(where: { $0 != .current }) else { return false }
        otra.activate()
        return true
    }

    func abrir(_ p: Pagina?, activando: Bool = true) {
        if let p { nav.pagina = p }
        if ventana == nil {
            let v = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1060, height: 700),
                             styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
            v.title = "Gorrión"
            v.titleVisibility = .hidden
            v.titlebarAppearsTransparent = true
            v.isMovableByWindowBackground = true
            v.backgroundColor = NSColor(white: 0.905, alpha: 1)
            v.appearance = NSAppearance(named: .aqua)
            v.isReleasedWhenClosed = false
            v.contentMinSize = NSSize(width: 940, height: 640)
            v.contentView = NSHostingView(rootView: Aparato(modelo: modelo, nav: nav))
            v.delegate = self
            v.center()
            v.setFrameAutosaveName("Aparato")
            ventana = v
            if modelo.settings.welcomed, !args.contains("--bienvenida") {
                if !vueloMostrado {
                    vueloMostrado = true
                    nav.vuelo = Date.now.addingTimeInterval(0.25)
                }
            } else {
                nav.saludo = Saludo()
            }
        }
        NSApp.setActivationPolicy(.regular)
        if activando { NSApp.activate() }
        ventana?.makeKeyAndOrderFront(nil)
        if nav.saludo == nil { ventana?.makeFirstResponder(nil) }
        modelo.refreshPermissions()
        empezarSaludo()
    }

    private func empezarSaludo() {
        if NSApp.isActive, ventana?.isVisible == true, nav.saludo != nil, nav.saludo?.inicio == nil { nav.saludo?.inicio = .now }
    }

    // CRÍTICO: al cerrar hay que devolver el foco; si Gorrión sigue activa sin ventana, el dictado no se pega en la app que se ve delante.
    func windowWillClose(_ n: Notification) {
        if let id = modelo.playingEntry { modelo.togglePlayback(id) }
        if modelo.testingMicrophone { modelo.toggleMicrophoneTest() }
        nav.sintonia.para()
        nav.vuelo = nil
        if nav.saludo != nil, nav.saludo?.salida == nil { nav.saludo = Saludo() }
        if NSApp.isActive { NSApp.hide(nil) }
        NSApp.setActivationPolicy(.accessory)
        // ARQUITECTURA: al cerrar la ventana se libera el NSHostingView, su IOSurface y las
        // imágenes de la interfaz para volver al mínimo de memoria en barra de menús.
        Task { @MainActor [weak self] in
            guard let self, let v = self.ventana, !v.isVisible else { return }
            v.delegate = nil
            v.contentView = nil
            self.ventana = nil
            Recursos.limpiarVentana()
            DockDeMuestra.limpiar()
        }
    }
    func windowDidBecomeKey(_ n: Notification) { empezarSaludo() }
    func windowDidDeminiaturize(_ n: Notification) { empezarSaludo() }
    func applicationDidBecomeActive(_ n: Notification) { modelo?.refreshPermissions(); empezarSaludo() }
    func applicationShouldHandleReopen(_ s: NSApplication, hasVisibleWindows f: Bool) -> Bool { abrir(nil); return true }
    func applicationShouldTerminateAfterLastWindowClosed(_ s: NSApplication) -> Bool { false }
    func applicationWillTerminate(_ n: Notification) { nav.confirmarBorrado(); vivo?.shutdown() }

    @objc private func abrirAjustes() { abrir(.ajustes) }

    private func ponerMenuPrincipal() {
        let idioma = withObservationTracking { modelo.settings.interfaceLanguage } onChange: { [weak self] in
            Task { @MainActor in self?.ponerMenuPrincipal() }
        }
        guard idioma != idiomaMenu else { return }
        idiomaMenu = idioma
        NSApp.mainMenu = menuPrincipal()
    }

    private func menuPrincipal() -> NSMenu {
        let raiz = NSMenu()
        func sub(_ titulo: String, _ items: [NSMenuItem]) {
            let i = NSMenuItem(); let m = NSMenu(title: titulo); items.forEach(m.addItem); i.submenu = m; raiz.addItem(i)
        }
        let ajustes = NSMenuItem(title: t("Ajustes", "Settings"), action: #selector(abrirAjustes), keyEquivalent: ",")
        ajustes.target = self
        sub("Gorrión", [
            NSMenuItem(title: t("Acerca de Gorrión", "About Gorrión"), action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: ""),
            .separator(), ajustes, .separator(),
            NSMenuItem(title: t("Ocultar Gorrión", "Hide Gorrión"), action: #selector(NSApplication.hide(_:)), keyEquivalent: "h"),
            NSMenuItem(title: t("Salir de Gorrión", "Quit Gorrión"), action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"),
        ])
        sub(t("Edición", "Edit"), [
            NSMenuItem(title: t("Deshacer", "Undo"), action: Selector(("undo:")), keyEquivalent: "z"),
            .separator(),
            NSMenuItem(title: t("Cortar", "Cut"), action: #selector(NSText.cut(_:)), keyEquivalent: "x"),
            NSMenuItem(title: t("Copiar", "Copy"), action: #selector(NSText.copy(_:)), keyEquivalent: "c"),
            NSMenuItem(title: t("Pegar", "Paste"), action: #selector(NSText.paste(_:)), keyEquivalent: "v"),
            NSMenuItem(title: t("Seleccionar todo", "Select All"), action: #selector(NSText.selectAll(_:)), keyEquivalent: "a"),
        ])
        sub(t("Ventana", "Window"), [
            NSMenuItem(title: t("Minimizar", "Minimize"), action: #selector(NSWindow.performMiniaturize(_:)), keyEquivalent: "m"),
            NSMenuItem(title: t("Cerrar", "Close"), action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w"),
        ])
        return raiz
    }
}
