import AppKit
import SwiftUI
import GorrionCore
import OSLog

final class PanelHUD: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }

    static func nuevo() -> PanelHUD {
        let p = PanelHUD(contentRect: NSRect(origin: .zero, size: VistaHUD.tamano), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        p.level = .statusBar
        p.collectionBehavior = [.canJoinAllSpaces, .canJoinAllApplications, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        p.isReleasedWhenClosed = false
        p.isOpaque = false
        p.backgroundColor = .clear
        p.hasShadow = true
        p.hidesOnDeactivate = false
        p.canHide = false
        p.isMovableByWindowBackground = true
        p.animationBehavior = .none
        p.appearance = NSAppearance(named: .aqua)
        return p
    }

    // CRÍTICO: la isla crece desde el centro; si está arrastrada a un borde, los botones de un fallo quedarían fuera de la pantalla.
    static func dentro(_ f: NSRect, de v: NSRect) -> NSRect {
        NSRect(origin: NSPoint(x: max(v.minX, min(f.minX, v.maxX - f.width)), y: f.minY), size: f.size)
    }

    static func sitio(_ t: CGSize, _ modelo: any GorrionModel) -> NSRect {
        let raton = NSEvent.mouseLocation
        let pantalla = (modelo.settings.hudOnActiveScreen ? NSScreen.screens.first { $0.frame.contains(raton) } : nil) ?? NSScreen.main ?? NSScreen.screens[0]
        let v = pantalla.visibleFrame
        return NSRect(x: (v.midX - t.width / 2).rounded(), y: v.minY + 16, width: t.width, height: t.height)
    }
}

@MainActor
final class ControlHUD {
    private let modelo: any GorrionModel
    let estado = EstadoHUD()
    private let enPantalla: Bool
    private(set) var pendientes: [Notice] = []
    private(set) var panel: PanelHUD
    private let vista: PrimeraPulsacion
    private var cierre: Task<Void, Never>?
    private var vigilanciaSenal: Task<Void, Never>?
    nonisolated(unsafe) private var observadorEspacio: NSObjectProtocol?
    private var ultimoAviso: Int
    private var mostradoEn = Date.distantPast
    private var fasePrevia: DictationPhase = .idle
    private let inicio = Sonido(.inicio)
    private let fin = Sonido(.fin)

    init(modelo: any GorrionModel, abrirHistorial: @escaping (UUID?) -> Void, enPantalla: Bool = true) {
        self.modelo = modelo
        self.enPantalla = enPantalla
        ultimoAviso = modelo.noticeID
        panel = PanelHUD.nuevo()
        vista = PrimeraPulsacion(rootView: AnyView(VistaHUD(modelo: modelo, estado: estado, abrirHistorial: abrirHistorial)))
        vista.sizingOptions = []
        panel.contentView = vista
        observadorEspacio = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.activeSpaceDidChangeNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.asegurarEnPantalla() }
        }
        if modelo.settings.sounds {
            inicio.preparar(modelo.settings.soundName); fin.preparar(modelo.settings.soundName)
        }
        observar()
    }

    deinit {
        if let observadorEspacio { NSWorkspace.shared.notificationCenter.removeObserver(observadorEspacio) }
    }

    private func observar() {
        withObservationTracking {
            _ = modelo.phase; _ = modelo.noticeID; _ = modelo.notice; _ = estado.aviso; _ = estado.tamano; _ = modelo.settings.hudStyle
        } onChange: { [weak self] in
            Task { @MainActor in self?.actualizar(); self?.observar() }
        }
    }

    private func actualizar() {
        ajustarTamano()
        let fase = modelo.phase
        if modelo.settings.sounds {
            if case .recording = fase, !grababa {
                Logger(subsystem: "com.sovgv.gorrion", category: "tiempos").notice("panel")
                inicio.suena(modelo.settings, salida: modelo.outputFactor)
            }
            if grababa, case .transcribing = fase { despedir() }
        }
        fasePrevia = fase
        if modelo.noticeID != ultimoAviso {
            ultimoAviso = modelo.noticeID
            recibir(modelo.notice, en: fase)
        }
        if fase != .idle {
            cierre?.cancel()
            if let a = reciente { pendientes.insert(a, at: 0) }
            estado.aviso = nil; estado.ultimo = nil
            if escucha { pendientes.removeAll { !espera($0) } }
            if !escucha { estado.sinSenal = false }
            mostrar()
        } else {
            estado.sinSenal = false
            if estado.aviso == nil, !pendientes.isEmpty { presentar(pendientes.removeFirst(), atrasado: true) }
            if estado.aviso != nil { mostrar() } else { ocultar() }
        }
    }

    private func despedir() {
        Task {
            await modelo.outputRestored()
            if case .recording = modelo.phase { return }
            fin.suena(modelo.settings)
        }
    }

    // CRÍTICO: un aviso que llega con otro dictado en marcha espera su turno; si se descarta, un fallo pasa sin que nadie lo vea.
    private func recibir(_ aviso: Notice?, en fase: DictationPhase) {
        guard let aviso else {
            if reciente == nil { estado.aviso = nil }
            return
        }
        if fase == .idle {
            pendientes.removeAll { !espera($0) }
            if let a = reciente { pendientes.insert(a, at: 0) }
            presentar(aviso)
        } else if aviso == .noMicrophoneSignal, escucha {
            vigilarSenal()
        } else if espera(aviso) {
            pendientes.append(aviso)
        } else if !escucha {
            pendientes.removeAll { !espera($0) }
            pendientes.insert(aviso, at: 0)
        }
    }

    private var reciente: Notice? {
        guard let a = estado.aviso, importa(a), Date.now.timeIntervalSince(mostradoEn) < 2 else { return nil }
        return a
    }

    private func importa(_ aviso: Notice) -> Bool {
        switch aviso {
        case .failed, .noSpeech: true
        case .delivered(_, let pegado, let otro, let dudoso): dudoso || !pegado || otro != nil
        default: false
        }
    }

    private func espera(_ aviso: Notice) -> Bool {
        if case .cancelled = aviso { true } else { importa(aviso) }
    }

    private func presentar(_ aviso: Notice, atrasado: Bool = false) {
        estado.aviso = aviso
        estado.ultimo = aviso
        estado.atrasado = atrasado
        mostradoEn = .now
        programarCierre()
    }

    private func ajustarTamano() {
        vestir()
        var f = panel.frame
        let t = estado.tamano
        guard abs(f.width - t.width) > 0.5 || abs(f.height - t.height) > 0.5 else { return }
        f.origin.x = (f.midX - t.width / 2).rounded()
        f.size = t
        if let v = panel.screen?.visibleFrame { f = PanelHUD.dentro(f, de: v) }
        panel.setFrame(f, display: true)
        if panel.hasShadow { Task { [weak self] in self?.panel.invalidateShadow() } }
    }

    private func vestir() {
        let suelta = EstiloIsla.de(modelo.settings.hudStyle).suelta
        panel.hasShadow = !suelta
        // Sin caja casi todo el panel es transparente; así macOS no deja pasar los clics a la app de debajo.
        if suelta { panel.ignoresMouseEvents = false }
    }

    private func vigilarSenal() {
        vigilanciaSenal?.cancel()
        estado.sinSenal = true
        vigilanciaSenal = Task { [weak self] in
            while let self, !Task.isCancelled, self.estado.sinSenal, self.escucha {
                if self.modelo.meter.level > 0.04 { self.estado.sinSenal = false }
                try? await Task.sleep(for: .milliseconds(200))
            }
            if let self, !Task.isCancelled { self.estado.sinSenal = false }
        }
    }

    private var escucha: Bool {
        switch modelo.phase { case .starting, .recording: true; default: false }
    }

    private var grababa: Bool { if case .recording = fasePrevia { true } else { false } }

    private func programarCierre() {
        cierre?.cancel()
        guard let a = estado.aviso else { return }
        let s: Double = switch a {
        case .delivered(_, let pegado, let otro, let dudoso): dudoso ? 4 : pegado && otro == nil ? 1.1 : 2.6
        case .cancelled(let id): (modelo.history.first { $0.id == id }?.duration ?? 0) > 60 ? 12 : 4
        case .failed: 7
        default: 2.4
        }
        cierre = Task { [weak self] in
            try? await Task.sleep(for: .seconds(s))
            while let self, self.estado.encima, !Task.isCancelled { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled, let self else { return }
            self.estado.aviso = nil
            self.modelo.dismissNotice()
        }
    }

    // CRÍTICO: macOS puede dejar un panel ya usado atado al escritorio y la isla no sale sobre las apps a pantalla completa; uno recién creado sale en todas.
    func renovarPanel() {
        let viejo = panel
        panel = PanelHUD.nuevo()
        panel.setFrame(viejo.frame, display: false)
        viejo.contentView = nil
        panel.contentView = vista
        vestir()
        viejo.close()
    }

    private func asegurarEnPantalla() {
        guard panel.isVisible, !panel.isOnActiveSpace, modelo.phase != .idle || estado.aviso != nil else { return }
        Logger(subsystem: "com.sovgv.gorrion", category: "isla").notice("la isla no estaba en el espacio activo; se rehace")
        renovarPanel()
        panel.orderFrontRegardless()
        estado.encima = panel.frame.contains(NSEvent.mouseLocation)
    }

    private func mostrar() {
        guard enPantalla, !panel.isVisible else { return }
        renovarPanel()
        let destino = PanelHUD.sitio(estado.tamano, modelo)
        panel.alphaValue = 0
        panel.setFrame(destino, display: true)
        panel.orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { $0.duration = 0.12; panel.animator().alphaValue = 1 }
        Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(200))
            self?.asegurarEnPantalla()
        }
    }

    private func ocultar() {
        guard panel.isVisible else { return }
        NSAnimationContext.runAnimationGroup { $0.duration = 0.14; panel.animator().alphaValue = 0 } completionHandler: { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.modelo.phase == .idle, self.estado.aviso == nil else { self?.panel.alphaValue = 1; return }
                self.panel.orderOut(nil)
                self.estado.encima = false
                self.estado.ultimo = nil
            }
        }
    }
}

final class PrimeraPulsacion: NSHostingView<AnyView> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}
