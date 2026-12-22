import SwiftUI
import GorrionCore

struct PantallaHistorial: View {
    let modelo: any GorrionModel
    @Bindable var nav: Navegacion
    @State private var busqueda = ""

    private var filtradas: [HistoryEntry] {
        modelo.history.filter { $0.id != nav.borrando && (busqueda.isEmpty || $0.text.localizedStandardContains(busqueda)) }
    }
    private var grupos: [(String, [HistoryEntry])] {
        var r: [(String, [HistoryEntry])] = []
        for e in filtradas {
            let d = Formato.dia(e.createdAt)
            if r.last?.0 == d { r[r.count - 1].1.append(e) } else { r.append((d, [e])) }
        }
        return r
    }

    var body: some View {
        VStack(spacing: 0) {
            if !modelo.history.isEmpty {
                CampoLCD(marcador: t("Buscar", "Search"), texto: $busqueda, icono: "magnifyingglass")
                    .padding(.horizontal, 28).padding(.bottom, 14)
            }
            if filtradas.isEmpty {
                Vacio(texto: busqueda.isEmpty ? t("Tus dictados aparecerán aquí", "Your dictations will appear here") : t("Nada con «\(busqueda)»", "Nothing for “\(busqueda)”"))
            } else {
                ScrollViewReader { lector in
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 0) {
                            ForEach(grupos, id: \.0) { g in
                                Grupo(titulo: g.0).padding(.top, 14).padding(.bottom, 6)
                                ForEach(g.1) { e in
                                    FilaHistorial(modelo: modelo, entrada: e, abierta: nav.entradaAbierta == e.id, borrar: {
                                        if modelo.playingEntry == e.id { modelo.togglePlayback(e.id) }
                                        nav.apartar(e.id, borrar: modelo.delete)
                                    }, alternar: {
                                        nav.entradaAbierta = nav.entradaAbierta == e.id ? nil : e.id
                                    }).id(e.id)
                                }
                            }
                        }
                        .padding(.horizontal, 28).padding(.bottom, 28)
                    }
                    .scrollIndicators(.never)
                    .onAppear { if let id = nav.entradaAbierta { lector.scrollTo(id, anchor: .top) } }
                    .onChange(of: nav.entradaAbierta) { _, id in if let id { withAnimation(.easeOut(duration: 0.2)) { lector.scrollTo(id) } } }
                }
            }
            if nav.borrando != nil {
                HStack(spacing: 12) {
                    Text(t("Dictado borrado", "Dictation deleted")).font(Letra.normal(13)).foregroundStyle(Tono.luz)
                    Spacer()
                    Button(t("Deshacer", "Undo"), action: nav.deshacerBorrado).buttonStyle(EstiloLCD())
                }
                .padding(.horizontal, 28).frame(height: 52).background(Tono.pantallaAlta)
            }
        }
        .onChange(of: busqueda) { if let id = modelo.playingEntry, !filtradas.contains(where: { $0.id == id }) { modelo.togglePlayback(id) } }
        .onDisappear { if let id = modelo.playingEntry { modelo.togglePlayback(id) } }
    }
}

struct Vacio: View {
    let texto: String
    var body: some View {
        VStack(spacing: 14) {
            Image(nsImage: Recursos.imagen("lcd-cerrado")).resizable().scaledToFit().frame(height: 74).opacity(0.5)
            Text(texto).font(Letra.normal(13)).foregroundStyle(Tono.luzMedia)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity).padding(.bottom, 60)
        .accessibilityElement(children: .combine)
    }
}

struct FilaHistorial: View {
    let modelo: any GorrionModel
    let entrada: HistoryEntry
    let abierta: Bool
    let borrar: () -> Void
    let alternar: () -> Void
    @State private var encima: Bool

    init(modelo: any GorrionModel, entrada: HistoryEntry, abierta: Bool, borrar: @escaping () -> Void, alternar: @escaping () -> Void, encima: Bool = false) {
        self.modelo = modelo; self.entrada = entrada; self.abierta = abierta
        self.borrar = borrar; self.alternar = alternar
        _encima = State(initialValue: encima)
    }

    private var sonando: Bool { modelo.playingEntry == entrada.id }
    private var rehaciendo: Bool { modelo.retranscribing.contains(entrada.id) || entrada.status == .pending }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 16) {
                Text(Formato.hora(entrada.createdAt)).font(Letra.pixel(13)).foregroundStyle(Tono.luzMedia).frame(width: 44, alignment: .leading)
                texto.frame(maxWidth: .infinity, alignment: .leading)
                if !abierta {
                    HStack(spacing: 6) {
                        if entrada.hasAudio && (encima || sonando) { BotonOir(modelo: modelo, id: entrada.id, peso: .mudo).frame(height: 14) }
                        ZStack(alignment: .trailing) {
                            Text(Formato.reloj(entrada.duration)).font(Letra.pixel(13)).foregroundStyle(Tono.luzMedia).opacity(encima && !entrada.text.isEmpty ? 0 : 1)
                            if encima && !entrada.text.isEmpty { BotonCopiar { modelo.copy(entrada.id) }.frame(height: 14) }
                        }.frame(width: 80, alignment: .trailing)
                    }.frame(width: 122, alignment: .trailing)
                }
            }
            .padding(.vertical, 12).contentShape(Rectangle())
            .onTapGesture(perform: alternar)
            .accessibilityElement(children: .combine).accessibilityAddTraits(.isButton)
            .accessibilityAction(.default, alternar)
            .accessibilityActions {
                if entrada.hasAudio { Button(sonando ? t("Parar", "Stop") : t("Reproducir", "Play")) { modelo.togglePlayback(entrada.id) } }
                if !entrada.text.isEmpty { Button(t("Copiar", "Copy")) { modelo.copy(entrada.id) } }
            }

            if abierta { detalle.padding(.leading, 60).padding(.bottom, 16) }
            Raya()
        }
        .onHover { encima = $0 }
    }

    @ViewBuilder private var texto: some View {
        VStack(alignment: .leading, spacing: 5) {
            if rehaciendo {
                Text(t("Transcribiendo", "Transcribing")).font(Letra.normal(14)).foregroundStyle(Tono.luzMedia)
            } else if entrada.text.isEmpty {
                Text(entrada.status == .cancelled ? t("Cancelado", "Cancelled") : t("Sin transcribir", "Not transcribed")).font(Letra.normal(14)).foregroundStyle(Tono.luzMedia)
            } else if abierta {
                Text(entrada.text).font(Letra.normal(14)).lineSpacing(5).foregroundStyle(Tono.luz).textSelection(.enabled).frame(maxWidth: 620, alignment: .leading)
            } else {
                Text(entrada.text).font(Letra.normal(14)).lineSpacing(3).foregroundStyle(Tono.luz).lineLimit(2)
            }
            if entrada.status == .failed, let m = entrada.errorMessage {
                Text(m).font(Letra.normal(12)).foregroundStyle(Tono.aviso)
            } else if entrada.status == .needsReview {
                Text(t("Puede faltar texto", "Text may be missing")).font(Letra.normal(12)).foregroundStyle(Tono.aviso)
            }
        }
    }

    private var detalle: some View {
        VStack(alignment: .leading, spacing: 14) {
            if entrada.hasAudio { Reproductor(modelo: modelo, entrada: entrada) }
            HStack(spacing: 8) {
                if !entrada.text.isEmpty { BotonCopiar { modelo.copy(entrada.id) } }
                if entrada.hasAudio {
                    Button(t("Volver a transcribir", "Transcribe again")) { modelo.retranscribe(entrada.id, with: nil) }
                        .buttonStyle(EstiloLCD(peso: entrada.text.isEmpty ? .principal : .normal)).disabled(rehaciendo)
                    Menu {
                        ForEach(motores, id: \.self) { m in Button(Formato.motor(m)) { modelo.retranscribe(entrada.id, with: m) } }
                    } label: { Text(t("Con otro motor", "With another engine")) }
                        .menuStyle(.button).buttonStyle(EstiloLCD(peso: .mudo)).menuIndicator(.hidden).fixedSize().disabled(rehaciendo)
                }
                Spacer()
                Text(pie).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia).lineLimit(1)
                Button(action: borrar) { Image(systemName: "trash").font(.system(size: 12)) }
                    .buttonStyle(EstiloLCD(peso: .mudo)).help(t("Borrar", "Delete")).accessibilityLabel(t("Borrar dictado", "Delete dictation"))
            }
        }
    }

    private var motores: [EngineID] {
        EngineID.allCases.filter(modelo.sirve)
    }

    private var pie: String {
        var p: [String] = []
        if let a = entrada.appName { p.append(a) }
        if entrada.engine != nil { p.append(Formato.motor(entrada.engine)) }
        if let t = entrada.processingTime { p.append(t.formatted(.number.precision(.fractionLength(1)).locale(Formato.es)) + " s") }
        return p.joined(separator: " · ")
    }
}

struct BotonOir: View {
    let modelo: any GorrionModel
    let id: UUID
    var peso = EstiloLCD.Peso.normal
    private var sonando: Bool { modelo.playingEntry == id }
    var body: some View {
        Button { modelo.togglePlayback(id) } label: {
            Image(systemName: sonando ? "stop.fill" : "play.fill").font(.system(size: 12)).frame(width: 12)
        }
        .buttonStyle(EstiloLCD(peso: peso)).accessibilityLabel(sonando ? t("Parar", "Stop") : t("Reproducir", "Play"))
    }
}

struct Reproductor: View {
    let modelo: any GorrionModel
    let entrada: HistoryEntry
    @State private var onda: [Float] = []
    private var sonando: Bool { modelo.playingEntry == entrada.id }

    var body: some View {
        HStack(spacing: 14) {
            BotonOir(modelo: modelo, id: entrada.id)
            let acento = Tono.naranja
            GeometryReader { g in
                Canvas { ctx, tam in
                    let paso: CGFloat = 5
                    let n = Int(tam.width / paso)
                    guard n > 0 else { return }
                    let corte = sonando ? CGFloat(modelo.playbackProgress) * tam.width : 0
                    for i in 0..<n {
                        let v = onda.isEmpty ? 0 : CGFloat(onda[min(onda.count - 1, i * onda.count / n)])
                        let h = max(2.5, v * tam.height)
                        let x = CGFloat(i) * paso
                        ctx.fill(Path(roundedRect: CGRect(x: x, y: (tam.height - h) / 2, width: 2.5, height: h), cornerRadius: 1.25),
                                 with: .color(x < corte ? acento : Tono.luzMedia))
                    }
                }
                .contentShape(Rectangle())
                .background(SinMoverVentana())
                .gesture(DragGesture(minimumDistance: 0).onEnded { v in
                    if !sonando { modelo.togglePlayback(entrada.id) }
                    modelo.seekPlayback(to: min(max(v.location.x / g.size.width, 0), 1))
                })
            }
            .frame(height: 30)
            Text(Formato.reloj(entrada.duration)).font(Letra.pixel(13)).foregroundStyle(Tono.luzMedia)
        }
        .task(id: entrada.id) { onda = await modelo.waveform(for: entrada.id, buckets: 140) }
    }
}
