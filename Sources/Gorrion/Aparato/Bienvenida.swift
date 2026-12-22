import SwiftUI
import GorrionCore

struct Saludo: Equatable {
    var inicio: Date?
    var salida: Date?

    @MainActor static func darPorVistaSiYaSeUso(_ modelo: any GorrionModel) {
        if !modelo.settings.welcomed, !modelo.history.isEmpty || modelo.stats.wordsTotal > 0 { modelo.settings.welcomed = true }
    }
}

struct EnsayoSaludo {
    var instante: Double
    var salida: Double?
    var nombre: String
}

enum Nombre {
    static let maximo = 30
    static func limpio(_ s: String) -> String {
        String(s.split(whereSeparator: \.isWhitespace).joined(separator: " ").prefix(maximo)).trimmingCharacters(in: .whitespaces)
    }
    @MainActor static func saludo(_ nombre: String) -> String {
        nombre.isEmpty ? t("Hola", "Hi") : t("Hola, \(nombre)", "Hi, \(nombre)")
    }
}

struct CabezaLCD {
    static let paso: CGFloat = 5
    static let cols = 58, filas = 57
    @MainActor static let picos: [[Double]] = ["lcd-cerrado", "lcd-medio", "lcd-abierto"].map { puntear($0) }

    @MainActor private static func puntear(_ nombre: String) -> [Double] {
        var datos = [UInt8](repeating: 0, count: cols * filas)
        datos.withUnsafeMutableBytes { b in
            guard let img = Recursos.imagen(nombre).cgImage(forProposedRect: nil, context: nil, hints: nil),
                  let c = CGContext(data: b.baseAddress, width: cols, height: filas, bitsPerComponent: 8, bytesPerRow: cols,
                                    space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return }
            c.interpolationQuality = .high
            c.draw(img, in: CGRect(x: 0, y: 0, width: cols, height: filas))
        }
        return datos.map { Double($0) / 255 }
    }
}

struct Bienvenida: View {
    static let onda = 0.5, pio = 2.55, sube = 3.15, escribe = 3.45, pregunta = 4.55
    static let apertura = 1.15, vuelo = 1.6, fin = 2.35

    let modelo: any GorrionModel
    @Bindable var nav: Navegacion
    private var instante: Double? { nav.ensayo?.instante }
    private var instanteDeSalida: Double? { nav.ensayo?.salida }
    private var nombreFijo: String? { nav.ensayo?.nombre }

    @Environment(\.accessibilityReduceMotion) private var quieto
    @State private var nombre = ""
    @State private var lista = false
    @State private var pico = 0
    private var sonido: Sintonia { nav.sintonia }
    @FocusState private var foco: Bool

    private var saliendo: Bool { nav.saludo?.salida != nil || instanteDeSalida != nil }
    private var texto: String { nombreFijo ?? nombre }

    var body: some View {
        ZStack {
            TimelineView(.animation(minimumInterval: 1 / 60, paused: nav.saludo?.inicio == nil || (lista && !saliendo))) { linea in
                let s = segundo(linea.date), x = salida(linea.date), p = picoEn(s, x)
                let frase = x == nil ? t("Hola, ¿cómo te llamas?", "Hi, what's your name?") : Nombre.saludo(Nombre.limpio(texto))
                let letras = quieto ? frase.count : Int(max(0, x.map { ($0 - 0.1) * 26 } ?? (s - Self.escribe) * 24))
                let sinMovimiento = quieto
                ZStack {
                    Canvas { ctx, tam in
                        if sinMovimiento { Self.pintarQuieto(ctx, tam, x) } else { Self.pintar(ctx, tam, s, x, p) }
                    }
                    escrito(frase, letras)
                        .font(Letra.puntos(38)).lineLimit(1).minimumScaleFactor(0.5)
                        .padding(.horizontal, 60)
                        .offset(y: 118)
                        .opacity(x.map { 1 - Self.suave(($0 - Self.apertura) / 0.18) } ?? 1)
                        .accessibilityLabel(frase)
                }
            }
            casilla
                .offset(y: 192)
                .opacity(opacidadCasilla)
                .animation(instante == nil ? .easeOut(duration: 0.3) : nil, value: opacidadCasilla)
                .disabled(opacidadCasilla == 0)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .contentShape(Rectangle())
        .onTapGesture { if !lista { saltar() } }
        .background {
            if !lista, nav.saludo?.inicio != nil {
                ForEach([KeyEquivalent.return, .space, .escape], id: \.character) { k in
                    Button("", action: saltar).keyboardShortcut(k, modifiers: []).buttonStyle(.plain).opacity(0).accessibilityHidden(true)
                }
            }
        }
        .environment(\.colorScheme, .dark)
        .task(id: nav.saludo) { await llevar() }
        .onChange(of: nav.saludo?.inicio == nil) { _, parado in
            if parado { lista = false; foco = false; sonido.para() }
        }
        .onChange(of: nombre) { _, n in
            if n.count > Nombre.maximo { nombre = String(n.prefix(Nombre.maximo)) }
            pico = 2
        }
        .task(id: pico) {
            guard pico > 0 else { return }
            try? await Task.sleep(for: .milliseconds(70))
            if !Task.isCancelled { pico -= 1 }
        }
    }

    private var opacidadCasilla: Double {
        if saliendo { return 0 }
        if let instante { return Self.suave((instante - Self.pregunta) / 0.3) }
        return lista ? 1 : 0
    }

    private var casilla: some View {
        HStack(spacing: 6) {
            Group {
                if let nombreFijo {
                    Text(nombreFijo.isEmpty ? t("Tu nombre", "Your name") : nombreFijo).foregroundStyle(nombreFijo.isEmpty ? Tono.luzBaja : Tono.luz)
                        .frame(maxWidth: .infinity, alignment: .leading)
                } else {
                    TextField("", text: $nombre, prompt: Text(t("Tu nombre", "Your name")).foregroundStyle(Tono.luzBaja))
                        .textFieldStyle(.plain).foregroundStyle(Tono.luz).tint(Tono.naranja)
                        .focused($foco).onSubmit(entrar)
                        .accessibilityLabel(t("Tu nombre", "Your name"))
                }
            }
            .font(Letra.normal(18)).padding(.leading, 16)
            Button(action: entrar) {
                Image(systemName: "arrow.right").font(.system(size: 15, weight: .semibold)).foregroundStyle(Tono.sobreNaranja)
                    .frame(width: 44, height: 40)
                    .background(Tono.naranja, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                    .contentShape(Rectangle())
            }
            .buttonStyle(EstiloLiso())
            .accessibilityLabel(t("Entrar", "Enter"))
        }
        .padding(6)
        .frame(width: 340, height: 52)
        .background(Tono.pantallaAlta, in: RoundedRectangle(cornerRadius: 13, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 13, style: .continuous).strokeBorder(Tono.luzMedia.opacity(0.55), lineWidth: 1))
    }

    private func escrito(_ frase: String, _ n: Int) -> Text {
        let visto = Text(String(frase.prefix(n))).foregroundStyle(Tono.luz)
        let resto = Text(String(frase.dropFirst(n))).foregroundStyle(.clear)
        return Text("\(visto)\(resto)")
    }

    private func segundo(_ ahora: Date) -> Double {
        if let instante { return instante }
        guard let i = nav.saludo?.inicio else { return 0 }
        return lista || quieto ? 60 : max(0, ahora.timeIntervalSince(i))
    }

    private func salida(_ ahora: Date) -> Double? {
        if let instanteDeSalida { return instanteDeSalida }
        return nav.saludo?.salida.map { max(0, ahora.timeIntervalSince($0)) }
    }

    private func picoEn(_ s: Double, _ x: Double?) -> Int {
        if let x { return Self.canto(x, desde: 0.1, veces: 3) }
        if s < 60, s >= Self.escribe { return Self.canto(s, desde: Self.escribe, veces: 5, cada: 0.19) }
        return max(pico, Self.canto(s, desde: Self.pio, veces: 3))
    }

    private static func canto(_ s: Double, desde: Double, veces: Int, cada: Double = 0.13) -> Int {
        let r = (s - desde) / cada
        guard r >= 0, r < Double(veces) else { return 0 }
        let f = r - r.rounded(.down)
        return f < 0.2 || f > 0.75 ? 1 : 2
    }

    private func llevar() async {
        guard instante == nil, let s = nav.saludo else { return }
        if let x = s.salida {
            try? await Task.sleep(for: .seconds(max(0, (quieto ? 1.2 : Self.fin) - Date.now.timeIntervalSince(x))))
            if !Task.isCancelled { nav.saludo = nil }
        } else if let i = s.inicio {
            if !lista, modelo.phase == .idle { sonido.suena("bienvenida", modelo.settings) }
            try? await Task.sleep(for: .seconds(quieto ? 0 : max(0, Self.pregunta - Date.now.timeIntervalSince(i))))
            if !Task.isCancelled { saltar() }
        }
    }

    private func saltar() {
        guard nav.saludo?.inicio != nil, !saliendo else { return }
        lista = true
        foco = true
    }

    private func entrar() {
        guard lista, !saliendo else { return }
        var a = modelo.settings
        a.userName = Nombre.limpio(nombre)
        a.welcomed = true
        modelo.settings = a
        if modelo.phase == .idle { sonido.suena("entrada", a) }
        foco = false
        nav.saludo?.salida = .now
        nav.vuelo = quieto ? nil : .now.addingTimeInterval(Self.vuelo)
    }

    private static func suave(_ v: Double) -> Double {
        let x = min(1, max(0, v))
        return x * x * (3 - 2 * x)
    }

    private static func azar(_ a: Int, _ b: Int) -> Double {
        let v = sin(Double(a) * 12.9898 + Double(b) * 78.233) * 43758.5453
        return v - v.rounded(.down)
    }

    private static func pintarQuieto(_ ctx: GraphicsContext, _ tam: CGSize, _ x: Double?) {
        var c = ctx
        c.opacity = 1 - suave(((x ?? 0) - 0.8) / 0.4)
        c.fill(Path(CGRect(origin: .zero, size: tam)), with: .color(Tono.pantalla))
        cabeza(c, tam, 60, nil, 0)
    }

    private static func pintar(_ ctx: GraphicsContext, _ tam: CGSize, _ s: Double, _ x: Double?, _ pico: Int) {
        let centro = CGPoint(x: tam.width / 2, y: tam.height / 2)
        let lejos = hypot(centro.x, centro.y)
        let abre = x.map { ($0 - apertura) / 0.75 } ?? -1

        if abre <= 0 {
            ctx.fill(Path(CGRect(origin: .zero, size: tam)), with: .color(Tono.pantalla))
        } else {
            let paso: CGFloat = 14
            var telon = Path()
            for i in 0...Int(tam.width / paso) + 1 {
                for j in 0...Int(tam.height / paso) + 1 {
                    let p = CGPoint(x: CGFloat(i) * paso, y: CGFloat(j) * paso)
                    let d = hypot(p.x - centro.x, p.y - centro.y) / lejos
                    let r = (1 - suave((abre - d * 0.62) / 0.38)) * paso * 0.76
                    if r > 0.3 { telon.addEllipse(in: CGRect(x: p.x - r, y: p.y - r, width: 2 * r, height: 2 * r)) }
                }
            }
            ctx.fill(telon, with: .color(Tono.pantalla))
        }

        let v = (s - onda) / 1.5
        if abre <= 0 {
            var capas = [Path](repeating: Path(), count: 6)
            let paso: CGFloat = 12
            let radio = (1 - pow(1 - min(1, max(0, v)), 2.2)) * (lejos + 190)
            for a in stride(from: 6.75, to: tam.width, by: paso) {
                for b in stride(from: 6.75, to: tam.height, by: paso) {
                    let atras = radio - hypot(a - centro.x, b - centro.y)
                    var luz = 0.0
                    if v > 0, atras > -14 {
                        luz = atras < 0 ? 1 + atras / 14 : exp(-atras / 62)
                        luz *= 1 - suave((v - 0.75) / 0.35)
                    }
                    let n = min(5, Int((luz * 5).rounded()))
                    let d = 1.5 + 5.5 * luz
                    if n > 0 { capas[n].addEllipse(in: CGRect(x: a - d / 2, y: b - d / 2, width: d, height: d)) }
                    else { capas[0].addRect(CGRect(x: a - 0.75, y: b - 0.75, width: 1.5, height: 1.5)) }
                }
            }
            ctx.fill(capas[0], with: .color(Tono.trama))
            for n in 1...5 { ctx.fill(capas[n], with: .color(Tono.luz.opacity(Double(n) / 5))) }
        }

        let piloto = suave((s - 0.12) / 0.1) * (1 - suave((s - 0.75) / 0.35))
        if piloto > 0.01 {
            let d = 9 + 5 * suave((s - onda) / 0.12)
            ctx.fill(Path(ellipseIn: CGRect(x: centro.x - d / 2, y: centro.y - d / 2, width: d, height: d)), with: .color(Tono.naranja.opacity(piloto)))
        }
        cabeza(ctx, tam, s, x, pico)
    }

    private static func cabeza(_ ctx: GraphicsContext, _ tam: CGSize, _ s: Double, _ x: Double?, _ pico: Int) {
        let q = CabezaLCD.picos[pico], paso = CabezaLCD.paso
        let alto = suave((s - sube) / 0.5) * 95
        let ox = tam.width / 2 - CGFloat(CabezaLCD.cols) * paso / 2
        let oy = tam.height / 2 - CGFloat(CabezaLCD.filas) * paso / 2 - alto
        let medio = Double(CabezaLCD.cols) / 2
        var capas = [Path](repeating: Path(), count: 5)
        for f in 0..<CabezaLCD.filas {
            for c in 0..<CabezaLCD.cols {
                let v = q[f * CabezaLCD.cols + c]
                guard v > 0.14 else { continue }
                let r = azar(c, f)
                let d = hypot(Double(c) - medio, Double(f) - medio) / medio
                let nace = suave((s - onda - 0.25 - d * 0.45 - r * 0.5) / 0.28)
                let muere = x.map { suave(($0 - apertura - d * 0.12 - r * 0.12) / 0.2) } ?? 0
                let vida = nace * (1 - muere)
                guard vida > 0.02 else { continue }
                let lado = paso * 0.84 * CGFloat(v.squareRoot()) * CGFloat(0.4 + 0.6 * vida)
                let p = CGPoint(x: ox + (CGFloat(c) + 0.5) * paso, y: oy + (CGFloat(f) + 0.5) * paso)
                capas[min(4, Int(vida * 5))].addEllipse(in: CGRect(x: p.x - lado / 2, y: p.y - lado / 2, width: lado, height: lado))
            }
        }
        for (i, p) in capas.enumerated() { ctx.fill(p, with: .color(Tono.luz.opacity(Double(i + 1) / 5))) }
    }
}
