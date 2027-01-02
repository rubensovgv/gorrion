import SwiftUI
import GorrionCore

struct PantallaApariencia: View {
    let modelo: any GorrionModel
    @Environment(\.accessibilityReduceMotion) private var quieto
    @Environment(\.controlActiveState) private var ventana
    @State private var desde = Date.now.addingTimeInterval(-12)
    @State private var ensayo = EnsayoIsla()
    private var voz: VozDeMuestra { VozDeMuestra(quieta: quieto) }

    private var estilo: EstiloIsla { .de(modelo.settings.hudStyle) }
    private var acento: Acento { .de(modelo.settings.accent) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                HStack {
                    Grupo(titulo: t("Isla flotante", "Floating island"))
                    Button(t("Ver en pantalla", "Show on screen")) { ensayo.ver(modelo, quieto: quieto) }
                        .buttonStyle(EstiloLCD()).fixedSize().disabled(modelo.phase != .idle || modelo.notice != nil)
                }
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 12), count: 3), spacing: 16) {
                    ForEach(EstiloIsla.allCases) { e in
                        Button { modelo.settings.hudStyle = e.rawValue } label: { ficha(e) }
                            .buttonStyle(EstiloLiso())
                            .accessibilityLabel(e.nombre)
                            .accessibilityAddTraits(e == estilo ? .isSelected : [])
                            .overlay(alignment: .bottomTrailing) { if e == .gorrion { invertir } }
                    }
                }
                .padding(.top, 10)
                .environment(\.muestraParada, quieto || ventana == .inactive)
                .environment(\.ritmoMuestra, 15)

                Grupo(titulo: "Color").padding(.top, 26)
                HStack(spacing: 8) {
                    ForEach(Acento.allCases, id: \.self) { a in
                        Button { modelo.settings.accent = a.rawValue } label: {
                            Circle().fill(a.color).frame(width: 26, height: 26).padding(5)
                                .overlay { if a == acento { Circle().strokeBorder(Tono.luz, lineWidth: 1.5) } }
                                .contentShape(Circle())
                        }
                        .buttonStyle(EstiloLiso())
                        .help(a.nombre).accessibilityLabel(a.nombre)
                        .accessibilityAddTraits(a == acento ? .isSelected : [])
                    }
                }
                .padding(.leading, -5).padding(.top, 12)
            }
            .padding(.horizontal, 28).padding(.bottom, 28)
        }
        .scrollIndicators(.never)
        .onDisappear { ensayo.parar() }
    }

    private var invertir: some View {
        let rotulo = modelo.settings.darkBird ? t("Gorrión en blanco", "White sparrow") : t("Gorrión en negro", "Black sparrow")
        return Button { modelo.settings.darkBird.toggle(); modelo.settings.hudStyle = EstiloIsla.gorrion.rawValue } label: {
            Image(systemName: modelo.settings.darkBird ? "circle.righthalf.filled" : "circle.lefthalf.filled")
                .font(.system(size: 14)).foregroundStyle(Tono.luz).frame(width: 28, height: 24).contentShape(Rectangle())
        }
        .buttonStyle(EstiloLiso()).offset(x: 6, y: 4)
        .help(rotulo).accessibilityLabel(rotulo)
    }

    private func ficha(_ e: EstiloIsla) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            muestra(e)
                .frame(maxWidth: .infinity).frame(height: 146)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .overlay { if e == estilo { RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(Tono.naranja, lineWidth: 2) } }
            Text(e.nombre).font(Letra.normal(13)).foregroundStyle(e == estilo ? Tono.luz : Tono.luzMedia)
        }
        .contentShape(Rectangle())
    }

    private func muestra(_ e: EstiloIsla) -> some View {
        EscritorioDeMuestra(claro: e == .gorrion && modelo.settings.darkBird)
            .overlay(alignment: .bottom) {
                IslaDeMuestra(estilo: e, pulso: .graba(desde), voz: voz, negro: modelo.settings.darkBird)
                    .scaleEffect(e == .larga ? 0.72 : 0.9, anchor: .bottom)
                    .fixedSize().frame(width: 0)
                    .padding(.bottom, 62)
            }
            .accessibilityHidden(true)
    }
}
