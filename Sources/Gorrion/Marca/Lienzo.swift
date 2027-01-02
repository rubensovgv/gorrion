import SwiftUI
import GorrionCore

/// ARQUITECTURA: TimelineView con Canvas rehace la vista entera en cada cuadro y gastaba un 10 % de CPU solo con la isla. Esto repinta un rectángulo pequeño y se para si no se ve.
struct Lienzo: NSViewRepresentable {
    var ritmo: Double = 24
    var parado = false
    let pintar: (CGContext, CGSize, Date) -> Void

    func makeNSView(context: Context) -> Tela { Tela() }
    func updateNSView(_ v: Tela, context: Context) {
        v.pintar = pintar
        v.ritmo = parado ? 0 : ritmo
        v.needsDisplay = true
    }
    static func dismantleNSView(_ v: Tela, coordinator: ()) { v.limpiar() }

    final class Tela: NSView {
        var pintar: ((CGContext, CGSize, Date) -> Void)?
        var ritmo = 0.0 { didSet { if ritmo != oldValue { ajustar() } } }
        nonisolated(unsafe) private var reloj: Timer?
        nonisolated(unsafe) private var visible: NSObjectProtocol?

        override var isFlipped: Bool { true }
        override var isOpaque: Bool { false }
        override func hitTest(_ p: NSPoint) -> NSView? { nil }
        override var mouseDownCanMoveWindow: Bool { true }

        init() {
            super.init(frame: .zero)
            wantsLayer = true
            layerContentsRedrawPolicy = .onSetNeedsDisplay
        }
        required init?(coder: NSCoder) { nil }

        deinit {
            reloj?.invalidate()
            if let visible { NotificationCenter.default.removeObserver(visible) }
        }

        func limpiar() {
            reloj?.invalidate()
            reloj = nil
            if let visible {
                NotificationCenter.default.removeObserver(visible)
                self.visible = nil
            }
            pintar = nil
        }

        override func viewDidMoveToWindow() {
            if let visible {
                NotificationCenter.default.removeObserver(visible)
                self.visible = nil
            }
            visible = window.map { w in
                NotificationCenter.default.addObserver(forName: NSWindow.didChangeOcclusionStateNotification, object: w, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.ajustar() }
                }
            }
            ajustar()
        }

        override func setFrameSize(_ s: NSSize) { super.setFrameSize(s); needsDisplay = true }

        private func ajustar() {
            reloj?.invalidate()
            reloj = nil
            guard ritmo > 0, let window, window.occlusionState.contains(.visible) else { return }
            let r = Timer(timeInterval: 1 / ritmo, repeats: true) { [weak self] _ in
                MainActor.assumeIsolated { self?.needsDisplay = true }
            }
            r.tolerance = 0.2 / ritmo
            RunLoop.main.add(r, forMode: .common)
            reloj = r
        }

        override func draw(_ r: NSRect) {
            guard let c = NSGraphicsContext.current?.cgContext else { return }
            pintar?(c, bounds.size, .now)
        }
    }
}

struct Pico<Contenido: View>: View {
    let medidor: any AudioMeter
    let activo: Bool
    @ViewBuilder let cuadro: (Int) -> Contenido
    @State private var abierto = 0

    var body: some View {
        cuadro(activo ? abierto : 0)
            .task(id: activo) {
                guard activo else { return }
                while !Task.isCancelled {
                    let v = medidor.levels(count: 3).max() ?? 0
                    let n = v < 0.14 ? 0 : v < 0.36 ? 1 : 2
                    if n != abierto { abierto = n }
                    try? await Task.sleep(for: .milliseconds(70), tolerance: .milliseconds(15))
                }
            }
    }
}

extension CGContext {
    func barra(_ r: CGRect, radio: CGFloat) {
        addPath(CGPath(roundedRect: r, cornerWidth: min(radio, r.width / 2), cornerHeight: min(radio, r.height / 2), transform: nil))
    }
}
