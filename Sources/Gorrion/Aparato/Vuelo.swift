import SwiftUI
import GorrionCore

struct CuadroVuelo {
    let cols: Int
    let filas: Int
    let luz: [UInt8]

    static let paso: CGFloat = 6

    @MainActor static let ciclo: [CuadroVuelo] = (1...6).compactMap { cargar("vuelo-\($0)") }

    @MainActor private static func cargar(_ nombre: String) -> CuadroVuelo? {
        guard let url = Recursos.url(nombre, "png", carpeta: "Ave"),
              let fuente = CGImageSourceCreateWithURL(url as CFURL, nil),
              let img = CGImageSourceCreateImageAtIndex(fuente, 0, nil) else { return nil }
        var datos = [UInt8](repeating: 0, count: img.width * img.height)
        let listo = datos.withUnsafeMutableBytes { b -> Bool in
            guard let c = CGContext(data: b.baseAddress, width: img.width, height: img.height, bitsPerComponent: 8, bytesPerRow: img.width,
                                    space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue) else { return false }
            c.draw(img, in: CGRect(x: 0, y: 0, width: img.width, height: img.height))
            return true
        }
        return listo ? CuadroVuelo(cols: img.width, filas: img.height, luz: datos) : nil
    }
}

struct VueloInicial: View {
    static let duracion = 2.4
    private static let entrada = 0.45, disolver = 1.35

    let inicio: Date
    var instante: Double? = nil
    let alTerminar: () -> Void

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 60)) { linea in
            let s = instante ?? linea.date.timeIntervalSince(inicio)
            Canvas { ctx, tam in Self.pintar(ctx, tam, max(0, s)) }
                .background(Tono.pantalla.opacity(1 - Self.suave((s - 1.85) / 0.5)))
        }
        .contentShape(Rectangle())
        .onTapGesture(perform: alTerminar)
        .accessibilityHidden(true)
        .task {
            guard instante == nil else { return }
            try? await Task.sleep(for: .seconds(max(0, Self.duracion - Date.now.timeIntervalSince(inicio))))
            if !Task.isCancelled { alTerminar() }
        }
    }

    private static func suave(_ v: Double) -> Double {
        let x = min(1, max(0, v))
        return x * x * (3 - 2 * x)
    }

    private static func azar(_ a: Int, _ b: Int) -> Double {
        var h = UInt64(truncatingIfNeeded: a &* 73_856_093 ^ b &* 19_349_663)
        h = (h ^ (h >> 30)) &* 0xBF58_476D_1CE4_E5B9
        h = (h ^ (h >> 27)) &* 0x94D0_49BB_1331_11EB
        return Double((h ^ (h >> 31)) % 10_000) / 10_000
    }

    private static func pintar(_ ctx: GraphicsContext, _ tam: CGSize, _ s: Double) {
        let ciclo = CuadroVuelo.ciclo
        guard !ciclo.isEmpty else { return }
        let q = ciclo[Int(s * 14) % ciclo.count]
        let paso = CuadroVuelo.paso
        let llegada = suave(s / 0.9)
        let balanceo = sin(s * 5) * 1.2
        let ox = (tam.width / paso - CGFloat(q.cols)) / 2 - (1 - llegada) * 26
        let oy = (tam.height / paso - CGFloat(q.filas)) / 2 + (1 - llegada) * 9 + balanceo
        let x0 = Int(ox.rounded()), y0 = Int(oy.rounded())

        var capas = [Path](repeating: Path(), count: 5)
        for f in 0..<q.filas {
            for c in 0..<q.cols {
                let v = Double(q.luz[f * q.cols + c]) / 255
                guard v > 0.12 else { continue }
                let r = azar(c, f)
                let nace = suave((s - r * entrada) / 0.16)
                let muere = (s - disolver - r * 0.55 - (1 - Double(c) / Double(q.cols)) * 0.2) / 0.32
                let vida = nace * (1 - suave(muere))
                guard vida > 0.02 else { continue }
                let fuga = suave(muere)
                let dx = -fuga * (4 + 10 * azar(f, c)), dy = fuga * (azar(c &+ 91, f) - 0.4) * 9
                let x = (CGFloat(x0 + c) + 0.5) * paso + (dx / 2).rounded() * paso
                let y = (CGFloat(y0 + f) + 0.5) * paso + (dy / 2).rounded() * paso
                let d = paso * 0.74 * CGFloat(v.squareRoot()) * CGFloat(0.55 + 0.45 * vida)
                capas[min(4, Int(vida * 5))].addEllipse(in: CGRect(x: x - d / 2, y: y - d / 2, width: d, height: d))
            }
        }
        for (i, p) in capas.enumerated() { ctx.fill(p, with: .color(Tono.luz.opacity(Double(i + 1) / 5))) }
    }
}
