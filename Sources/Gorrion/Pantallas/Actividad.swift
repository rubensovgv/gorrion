import SwiftUI
import GorrionCore

struct PantallaActividad: View {
    let modelo: any GorrionModel
    @Bindable var nav: Navegacion

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 30) {
                Preparacion(modelo: modelo, nav: nav)

                HStack(alignment: .top, spacing: 0) {
                    cifra(Formato.numero(modelo.stats.wordsThisMonth), t("palabras este mes", "words this month")).frame(maxWidth: .infinity, alignment: .leading)
                    cifra("\(modelo.stats.currentStreak)", modelo.stats.currentStreak == 1 ? t("día seguido", "day in a row") : t("días seguidos", "days in a row")).frame(maxWidth: .infinity, alignment: .leading)
                    cifra(Formato.tiempo(modelo.stats.secondsSaved), t("de ahorro", "saved")).frame(maxWidth: .infinity, alignment: .leading)
                }

                Calendario(dias: modelo.stats.days, racha: modelo.stats.currentStreak)

                Rejillita(stats: modelo.stats)

                VStack(spacing: 0) {
                    ForEach(modelo.history.filter { !$0.text.isEmpty }.prefix(3)) { e in
                        Ultima(modelo: modelo, entrada: e) { nav.entradaAbierta = e.id; nav.pagina = .historial }
                    }
                }
                .padding(.top, -20)
            }
            .padding(.horizontal, 28).padding(.top, 6).padding(.bottom, 28)
        }
        .scrollIndicators(.never)
    }

    private func cifra(_ n: String, _ t: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(n).font(Letra.puntos(44)).foregroundStyle(Tono.luz).lineLimit(1)
            Text(t).font(Letra.normal(13)).foregroundStyle(Tono.luzMedia)
        }
        .accessibilityElement(children: .combine)
    }
}

struct Rejillita: View {
    let stats: Stats
    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            dato(Formato.numero(stats.wordsToday), t("hoy", "today"))
            dato(Formato.numero(stats.wordsTotal), t("en total", "in total"))
            dato(Formato.numero(stats.wordsLocal), t("en local", "on this Mac"))
            dato("\(stats.wordsPerMinute)", t("palabras por minuto", "words per minute"))
            dato("\(stats.bestStreak)", t("mejor racha", "best streak"))
        }
        .padding(.vertical, 16)
        .overlay(alignment: .top) { Raya() }.overlay(alignment: .bottom) { Raya() }
    }
    private func dato(_ n: String, _ t: String) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(n).font(Letra.pixel(17)).foregroundStyle(Tono.luz)
            Text(t).font(Letra.normal(12)).foregroundStyle(Tono.luzMedia).lineLimit(1)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}

struct Ultima: View {
    let modelo: any GorrionModel
    let entrada: HistoryEntry
    let abrir: () -> Void
    var body: some View {
        HStack(alignment: .center, spacing: 16) {
            Button(action: abrir) {
                HStack(alignment: .firstTextBaseline, spacing: 16) {
                    Text(Formato.hora(entrada.createdAt)).font(Letra.pixel(13)).foregroundStyle(Tono.luzMedia).frame(width: 44, alignment: .leading)
                    Text(entrada.text).font(Letra.normal(14)).lineSpacing(3).foregroundStyle(Tono.luz).lineLimit(2).multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(EstiloLiso())
            BotonCopiar { modelo.copy(entrada.id) }
        }
        .frame(minHeight: 54)
        .overlay(alignment: .bottom) { Raya() }
    }
}

struct BotonCopiar: View {
    let accion: () -> Void
    @State private var hecho = false
    var body: some View {
        Button {
            accion(); hecho = true
            Task { try? await Task.sleep(for: .seconds(1.4)); hecho = false }
        } label: { Text(hecho ? t("Copiado", "Copied") : t("Copiar", "Copy")).frame(minWidth: 50) }
        .buttonStyle(EstiloLCD())
    }
}

struct Calendario: View {
    let dias: [DayStat]
    let racha: Int
    @State private var encima: Celda?

    struct Celda: Equatable { var fecha: Date; var palabras: Int; var x: CGFloat; var y: CGFloat }

    private static let izquierda: CGFloat = 22
    private static let arriba: CGFloat = 20

    private static func calendario() -> Calendar {
        var c = Calendar(identifier: .gregorian)
        c.firstWeekday = 2
        c.locale = Formato.es
        return c
    }

    var body: some View {
        let cal = Self.calendario()
        let semanas = 53
        let hoy = cal.startOfDay(for: .now)
        let lunes = cal.dateInterval(of: .weekOfYear, for: hoy)!.start
        let inicio = cal.date(byAdding: .weekOfYear, value: -(semanas - 1), to: lunes)!
        let mapa = Dictionary(dias.map { (cal.startOfDay(for: $0.day), $0.words) }, uniquingKeysWith: +)
        let cortes = Self.cortes(dias.map(\.words))
        let finRacha = (mapa[hoy] ?? 0) > 0 ? hoy : cal.date(byAdding: .day, value: -1, to: hoy)!
        let inicioRacha = cal.date(byAdding: .day, value: -(max(racha, 1) - 1), to: finRacha)!

        GeometryReader { g in
            let ancho = g.size.width
            let paso = min(16, (g.size.width - Self.izquierda) / CGFloat(semanas))
            let lado = paso * 0.74

            RejillaCalendario(
                cal: cal, semanas: semanas, paso: paso, lado: lado, hoy: hoy, inicio: inicio,
                mapa: mapa, cortes: cortes, racha: racha, inicioRacha: inicioRacha, finRacha: finRacha
            )
            .equatable()
            .onContinuousHover { fase in
                guard case .active(let p) = fase else { encima = nil; return }
                let s = Int((p.x - Self.izquierda) / paso), d = Int((p.y - Self.arriba) / paso)
                guard p.x >= Self.izquierda, p.y >= Self.arriba, s < semanas, d < 7,
                      let f = cal.date(byAdding: .day, value: s * 7 + d, to: inicio), f <= hoy else { encima = nil; return }
                let nueva = Celda(fecha: f, palabras: mapa[f] ?? 0, x: Self.izquierda + CGFloat(s) * paso + lado / 2, y: Self.arriba + CGFloat(d) * paso)
                if nueva != encima { encima = nueva }
            }
            .overlay(alignment: .topLeading) {
                if let e = encima {
                    Text("\(e.fecha.formatted(.dateTime.day().month(.wide).locale(Formato.es))) · \(Formato.palabras(e.palabras))")
                        .font(Letra.media(12)).foregroundStyle(Tono.serigrafia).fixedSize()
                        .padding(.horizontal, 9).frame(height: 26)
                        .background(Tono.luz, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                        .alignmentGuide(.leading) { v in min(max(v.width / 2 - e.x, -(ancho - v.width)), 0) }
                        .offset(y: e.y - 32)
                        .allowsHitTesting(false)
                }
            }
        }
        .frame(height: Self.arriba + 16 * 7 - 4)
        .accessibilityElement()
        .accessibilityLabel(t("Calendario de uso del último año", "Usage calendar for the past year"))
        .accessibilityValue(t("\(dias.filter { $0.words > 0 }.count) días con dictados, racha de \(racha)", "\(dias.filter { $0.words > 0 }.count) days with dictation, streak of \(racha)"))
    }

    private static func cortes(_ v: [Int]) -> [Int] {
        let o = v.filter { $0 > 0 }.sorted()
        guard !o.isEmpty else { return [1, 1, 1] }
        return [0.25, 0.5, 0.8].map { o[min(o.count - 1, Int(Double(o.count) * $0))] }
    }

    fileprivate static func color(_ n: Int, _ c: [Int], _ racha: Bool) -> Color {
        guard n > 0 else { return Color(gris: 0.12) }
        let nivel = n >= c[2] ? 3 : n >= c[1] ? 2 : n >= c[0] ? 1 : 0
        return racha
            ? Tono.naranja.opacity([0.55, 0.7, 0.85, 1][nivel])
            : Color(gris: [0.27, 0.43, 0.63, 0.92][nivel])
    }
}

private struct RejillaCalendario: View, Equatable {
    let cal: Calendar
    let semanas: Int
    let paso: CGFloat
    let lado: CGFloat
    let hoy: Date
    let inicio: Date
    let mapa: [Date: Int]
    let cortes: [Int]
    let racha: Int
    let inicioRacha: Date
    let finRacha: Date

    nonisolated static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.semanas == rhs.semanas && lhs.paso == rhs.paso && lhs.hoy == rhs.hoy
            && lhs.racha == rhs.racha && lhs.mapa == rhs.mapa && lhs.cal.locale == rhs.cal.locale
    }

    var body: some View {
        let izquierda: CGFloat = 22
        let arriba: CGFloat = 20
        Canvas { ctx, _ in
            var mesPrevio = -1, ultimaX: CGFloat = -100
            for s in 0..<semanas {
                let base = cal.date(byAdding: .weekOfYear, value: s, to: inicio)!
                let mes = cal.component(.month, from: base)
                let x = izquierda + CGFloat(s) * paso
                if mes != mesPrevio {
                    if s > 0 || cal.component(.day, from: base) < 15, x - ultimaX > 34, s < semanas - 2 {
                        let t = base.formatted(.dateTime.month(.abbreviated).locale(Formato.es))
                        ctx.draw(Text(t).font(Letra.normal(11)).foregroundStyle(Tono.luzMedia), at: CGPoint(x: x, y: 5), anchor: .leading)
                        ultimaX = x
                    }
                    mesPrevio = mes
                }
                for d in 0..<7 {
                    let f = cal.date(byAdding: .day, value: d, to: base)!
                    if f > hoy { continue }
                    let n = mapa[f] ?? 0
                    let r = CGRect(x: x, y: arriba + CGFloat(d) * paso, width: lado, height: lado)
                    let forma = Path(roundedRect: r, cornerRadius: 2.5)
                    let enRacha = racha > 0 && n > 0 && f >= inicioRacha && f <= finRacha
                    ctx.fill(forma, with: .color(Calendario.color(n, cortes, enRacha)))
                }
            }
            for (d, t) in [(0, GorrionCore.t("L", "M")), (2, GorrionCore.t("X", "W")), (4, GorrionCore.t("V", "F"))] {
                ctx.draw(Text(t).font(Letra.normal(11)).foregroundStyle(Tono.luzMedia), at: CGPoint(x: 0, y: arriba + CGFloat(d) * paso + lado / 2), anchor: .leading)
            }
        }
    }
}

struct Preparacion: View {
    let modelo: any GorrionModel
    @Bindable var nav: Navegacion

    private var hayMotor: Bool {
        modelo.sirve(modelo.settings.engine)
    }

    var body: some View {
        let faltaMicro = modelo.microphonePermission != .granted
        let faltaAcceso = modelo.accessibilityPermission != .granted
        if faltaMicro || faltaAcceso || !hayMotor {
            VStack(spacing: 0) {
                if !hayMotor {
                    Fila(titulo: t("Elige con qué transcribir", "Choose what to transcribe with")) {
                        Button(t("Ver modelos", "See models")) { nav.pagina = .modelos }.buttonStyle(EstiloLCD(peso: .principal))
                    }
                }
                if faltaMicro {
                    Fila(titulo: t("Permite usar el micrófono", "Allow the microphone")) {
                        Button(modelo.microphonePermission == .denied ? t("Abrir Ajustes", "Open Settings") : t("Permitir", "Allow")) { Task { await modelo.requestMicrophone() } }
                            .buttonStyle(EstiloLCD(peso: .principal))
                    }
                }
                if faltaAcceso {
                    Fila(titulo: t("Permite pegar en otras apps", "Allow pasting into other apps"), detalle: t("Sin este permiso el texto solo se copia", "Without it, text is only copied")) {
                        Button(t("Permitir", "Allow")) { modelo.requestAccessibility() }.buttonStyle(EstiloLCD(peso: .principal))
                    }
                }
            }
            .padding(.horizontal, 16)
            .background(Tono.pantallaAlta, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        }
    }
}
