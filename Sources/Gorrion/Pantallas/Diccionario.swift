import SwiftUI
import GorrionCore

struct PantallaDiccionario: View {
    let modelo: any GorrionModel
    @State private var nueva = ""
    @State private var suena = ""
    @State private var busqueda = ""
    @State private var editando: UUID?
    @State private var repetida = false

    private var terminos: [DictionaryTerm] {
        modelo.terms.filter { busqueda.isEmpty || $0.term.localizedStandardContains(busqueda) || $0.soundsLike.contains { $0.localizedStandardContains(busqueda) } }
            .sorted { $0.term.localizedStandardCompare($1.term) == .orderedAscending }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                CampoLCD(marcador: t("Palabra o nombre", "Word or name"), texto: $nueva, alEnviar: anadir)
                CampoLCD(marcador: t("Lo que a veces entiende mal", "What it sometimes mishears"), texto: $suena, alEnviar: anadir)
                Button(t("Añadir", "Add"), action: anadir).buttonStyle(EstiloLCD(peso: .principal))
                    .disabled(nueva.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            .padding(.horizontal, 28)

            HStack(spacing: 10) {
                Text(repetida ? t("Esa palabra ya está", "Already in the list") : modelo.terms.count == 1 ? t("1 palabra", "1 word") : t("\(modelo.terms.count) palabras", "\(modelo.terms.count) words"))
                    .font(Letra.normal(12)).foregroundStyle(repetida ? Tono.aviso : Tono.luzMedia)
                Spacer()
                if modelo.importableHandyTerms > 0 {
                    Button(t("Traer \(modelo.importableHandyTerms) de Handy", "Import \(modelo.importableHandyTerms) from Handy")) { modelo.importHandyTerms() }.buttonStyle(EstiloLCD())
                }
                CampoLCD(marcador: t("Buscar", "Search"), texto: $busqueda, icono: "magnifyingglass").frame(width: 180)
            }
            .padding(.horizontal, 28).padding(.vertical, 14)

            if terminos.isEmpty {
                Vacio(texto: modelo.terms.isEmpty ? t("Añade nombres y palabras que quieras ver bien escritas", "Add names and words you want spelled right") : t("Nada con «\(busqueda)»", "Nothing for “\(busqueda)”"))
            } else {
                ScrollView {
                    LazyVGrid(columns: [GridItem(.flexible(), spacing: 28), GridItem(.flexible())], alignment: .leading, spacing: 0) {
                        ForEach(terminos) { t in FilaTermino(modelo: modelo, termino: t, editando: $editando) }
                    }
                    .padding(.horizontal, 28).padding(.bottom, 28)
                }
                .scrollIndicators(.never)
            }
        }
    }

    private func anadir() {
        let t = nueva.trimmingCharacters(in: .whitespaces)
        guard !t.isEmpty else { return }
        repetida = !modelo.addTerm(t, soundsLike: Self.partir(suena))
        if !repetida { nueva = ""; suena = "" }
    }

    static func partir(_ s: String) -> [String] {
        s.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }
}

struct FilaTermino: View {
    let modelo: any GorrionModel
    let termino: DictionaryTerm
    @Binding var editando: UUID?
    @State private var encima = false
    @State private var palabra = ""
    @State private var suena = ""

    var body: some View {
        Group {
            if editando == termino.id {
                HStack(spacing: 6) {
                    CampoLCD(marcador: t("Palabra", "Word"), texto: $palabra, alEnviar: guardar)
                    CampoLCD(marcador: t("Entiende mal", "Mishears"), texto: $suena, alEnviar: guardar)
                    Button(t("Guardar", "Save"), action: guardar).buttonStyle(EstiloLCD())
                }
            } else {
                HStack(spacing: 8) {
                    Text(termino.term).font(Letra.normal(14)).foregroundStyle(Tono.luz).lineLimit(1)
                    if !termino.soundsLike.isEmpty {
                        Text(termino.soundsLike.joined(separator: ", ")).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia).lineLimit(1)
                            .help(termino.soundsLike.joined(separator: ", "))
                    }
                    Spacer(minLength: 4)
                    HStack(spacing: 0) {
                        Button { palabra = termino.term; suena = termino.soundsLike.joined(separator: ", "); editando = termino.id } label: { Image(systemName: "pencil") }
                            .buttonStyle(EstiloLCD(peso: .mudo)).help(t("Editar", "Edit")).accessibilityLabel(t("Editar \(termino.term)", "Edit \(termino.term)"))
                        Button { modelo.deleteTerm(termino.id) } label: { Image(systemName: "trash") }
                            .buttonStyle(EstiloLCD(peso: .mudo)).help(t("Borrar", "Delete")).accessibilityLabel(t("Borrar \(termino.term)", "Delete \(termino.term)"))
                    }
                    .font(.system(size: 12)).opacity(encima ? 1 : 0.8)
                }
            }
        }
        .frame(height: 42)
        .overlay(alignment: .bottom) { Raya() }
        .contentShape(Rectangle()).onHover { encima = $0 }
    }

    private func guardar() {
        var t = termino
        t.term = palabra.trimmingCharacters(in: .whitespaces)
        t.soundsLike = PantallaDiccionario.partir(suena)
        if !t.term.isEmpty { modelo.updateTerm(t) }
        editando = nil
    }
}
