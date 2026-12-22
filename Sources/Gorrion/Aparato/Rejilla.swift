import SwiftUI
import GorrionCore

struct RejillaAltavoz: View {
    let medidor: any AudioMeter
    let grabando: Bool
    @Environment(\.accessibilityReduceMotion) private var quieto

    var body: some View {
        let acento = Acento.actual.nsColor.cgColor
        Lienzo(ritmo: 20, parado: !grabando || quieto) { c, tam, _ in
            let paso: CGFloat = 8
            let cols = Int(tam.width / paso), filas = Int(tam.height / paso)
            guard cols > 0, filas > 0 else { return }
            let ox = (tam.width - CGFloat(cols - 1) * paso) / 2
            let oy = (tam.height - CGFloat(filas - 1) * paso) / 2
            let niveles = grabando && !quieto ? medidor.levels(count: min(64, cols)) : []
            var apagados = [CGRect](), encendidos = [CGRect]()
            for x in 0..<cols {
                let alto = x < niveles.count ? CGFloat(niveles[x]) * CGFloat(filas) * 0.5 : 0
                for f in 0..<filas {
                    let d = abs(CGFloat(f) - CGFloat(filas - 1) / 2)
                    let r = CGRect(x: ox + CGFloat(x) * paso - 1.6, y: oy + CGFloat(f) * paso - 1.6, width: 3.2, height: 3.2)
                    if d < alto { encendidos.append(r) } else { apagados.append(r) }
                }
            }
            c.setFillColor(gray: 0.13, alpha: 0.78)
            for r in apagados { c.addEllipse(in: r) }
            c.fillPath()
            c.setFillColor(acento)
            for r in encendidos { c.addEllipse(in: r) }
            c.fillPath()
        }
        .accessibilityHidden(true)
    }
}

struct TramaLCD: View {
    var body: some View {
        Canvas { ctx, tam in
            var p = Path()
            for x in stride(from: 6.0, to: tam.width, by: 12) {
                for y in stride(from: 6.0, to: tam.height, by: 12) {
                    p.addRect(CGRect(x: x, y: y, width: 1.5, height: 1.5))
                }
            }
            ctx.fill(p, with: .color(Tono.trama))
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}
