use crate::{
    interfaz::{
        aparato::{Pagina, Vista, desplazar},
        formato,
        piezas::*,
        tema::*,
    },
    orden::{Modelo, Orden, sirve},
};
use chrono::{Datelike, Days, Local, NaiveDate};
use egui::{Align, Align2, Id, Rect, Sense, Stroke, Ui, WidgetInfo, Role, pos2, vec2};
use gorrion_nucleo::{
    contrato::{DayStat, Estado, HistoryEntry, PermissionState, Stats},
    idioma::t,
};
use std::collections::HashMap;

pub fn pintar(ui: &mut Ui, zona: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    desplazar(ui, zona, "actividad", 6, |ui| {
        preparacion(ui, m, e, v);
        cifras(ui, &e.stats);
        ui.add_space(30.0);
        calendario(ui, &e.stats.days, e.stats.current_streak);
        ui.add_space(30.0);
        rejilla(ui, &e.stats);
        ui.add_space(10.0);
        for h in e.history.iter().filter(|h| !h.text.is_empty()).take(3) {
            if ultima(ui, m, h) {
                v.entrada = Some(h.id);
                v.pagina = Pagina::Historial;
            }
        }
    });
}

fn preparacion(ui: &mut Ui, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    let sin_motor = !sirve(e, e.settings.engine);
    let sin_micro = e.microphone_permission != PermissionState::Granted;
    let sin_pegar = e.paste_permission != PermissionState::Granted;
    if !(sin_motor || sin_micro || sin_pegar) {
        return;
    }
    egui::Frame::new().fill(PANTALLA_ALTA).corner_radius(10.0).inner_margin(egui::Margin::symmetric(16, 0)).show(ui, |ui| {
        let boton = |ui: &mut Ui, clave: &str, titulo, detalle, texto| {
            let r = fila(ui, titulo, detalle);
            Derecha::de(r, 0.0).boton(ui, Id::unique(("preparar", clave)), Boton::texto(texto).peso(Peso::Principal)).clicked()
        };
        if sin_motor && boton(ui, "motor", t("Elige con qué transcribir", "Choose what to transcribe with"), None, t("Ver modelos", "See models")) {
            v.pagina = Pagina::Modelos;
        }
        let negado = e.microphone_permission == PermissionState::Denied;
        let texto = if negado { t("Abrir Ajustes", "Open Settings") } else { t("Permitir", "Allow") };
        if sin_micro && boton(ui, "micro", t("Permite usar el micrófono", "Allow the microphone"), None, texto) {
            m.ordenar(Orden::PedirMicrofono);
        }
        let detalle = t("Sin este permiso el texto solo se copia", "Without it, text is only copied");
        if sin_pegar && boton(ui, "pegar", t("Permite pegar en otras apps", "Allow pasting into other apps"), Some(detalle), t("Permitir", "Allow")) {
            m.ordenar(Orden::PedirPegado);
        }
    });
    ui.add_space(30.0);
}

fn cifras(ui: &mut Ui, s: &Stats) {
    let r = renglon(ui, 78.0);
    let dias = if s.current_streak == 1 { t("día seguido", "day in a row") } else { t("días seguidos", "days in a row") };
    let datos = [
        (formato::numero(s.words_month), t("palabras este mes", "words this month")),
        (s.current_streak.to_string(), dias),
        (formato::tiempo(s.seconds_saved), t("de ahorro", "saved")),
    ];
    for (i, (n, rotulo)) in datos.iter().enumerate() {
        let x = r.left() + r.width() / 3.0 * i as f32;
        escribir(ui, pos2(x, r.top()), Align2::LEFT_TOP, n, letra::puntos(44.0), LUZ);
        escribir_corto(ui, pos2(x, r.bottom()), Align2::LEFT_BOTTOM, rotulo, letra::normal(13.0), LUZ_MEDIA, r.width() / 3.0 - 6.0);
    }
}

fn rejilla(ui: &mut Ui, s: &Stats) {
    let r = renglon(ui, 32.0 + 22.0 + 3.0 + 15.6);
    raya(ui, r);
    raya(ui, Rect::from_min_size(r.min, vec2(r.width(), 1.0)));
    let datos = [
        (formato::numero(s.words_today), t("hoy", "today")),
        (formato::numero(s.words_total), t("en total", "in total")),
        (formato::numero(s.words_local), t("en local", "on this computer")),
        (s.words_per_minute.to_string(), t("palabras por minuto", "words per minute")),
        (s.best_streak.to_string(), t("mejor racha", "best streak")),
    ];
    for (i, (n, rotulo)) in datos.iter().enumerate() {
        let x = r.left() + r.width() / 5.0 * i as f32;
        escribir(ui, pos2(x, r.top() + 16.0), Align2::LEFT_TOP, n, letra::pixel(17.0), LUZ);
        escribir_corto(ui, pos2(x, r.bottom() - 16.0), Align2::LEFT_BOTTOM, rotulo, letra::normal(12.0), LUZ_MEDIA, r.width() / 5.0 - 6.0);
    }
}

fn ultima(ui: &mut Ui, m: &dyn Modelo, h: &HistoryEntry) -> bool {
    let ancho = ui.available_width() - 60.0 - 16.0 - ancho_copiar(ui);
    let g = parrafo(ui, &h.text, letra::normal(14.0), LUZ, ancho, 2, 3.0);
    let alto = alto_parrafo(&g, 3.0);
    let r = renglon(ui, (alto + 0.0).max(54.0));
    raya(ui, r);
    let arriba = r.center().y - alto / 2.0;
    let q = pulsable(ui, Rect::from_min_max(r.min, pos2(r.right() - ancho_copiar(ui) - 16.0, r.bottom())), Id::unique(("ultima", h.id)), true);
    rotular(&q, Role::Button, true, &h.text);
    foco(ui, &q, q.rect.shrink(4.0), 5.0, LUZ_MEDIA);
    let base = arriba + 14.07;
    en_base(ui, r.left(), base, Align::Min, &formato::hora(h.created), letra::pixel(13.0), LUZ_MEDIA);
    pintar_parrafo(ui, pos2(r.left() + 60.0, arriba), g, 3.0);
    let ancho = Boton::texto(t("Copiar", "Copy")).minimo(50.0).ancho(ui);
    if boton_copiar(ui, Id::unique(("copiar-ultima", h.id)), pos2(r.right() - ancho, r.center().y)) {
        m.ordenar(Orden::Copiar(h.id));
    }
    q.clicked()
}

fn cortes(dias: &[DayStat]) -> [u64; 3] {
    let mut o: Vec<u64> = dias.iter().map(|d| d.words).filter(|n| *n > 0).collect();
    if o.is_empty() {
        return [1; 3];
    }
    o.sort_unstable();
    [0.25, 0.5, 0.8].map(|f| o[(o.len() - 1).min((o.len() as f64 * f) as usize)])
}

fn calendario(ui: &mut Ui, dias: &[DayStat], racha: u64) {
    const SEMANAS: i64 = 53;
    let (izquierda, arriba) = (22.0, 20.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), arriba + 16.0 * 7.0 - 4.0), Sense::hover());
    let paso = ((r.width() - izquierda) / SEMANAS as f32).min(16.0);
    let lado = paso * 0.74;
    let hoy = Local::now().date_naive();
    let lunes = hoy - Days::new(u64::from(hoy.weekday().num_days_from_monday()));
    let inicio = lunes - Days::new(7 * (SEMANAS as u64 - 1));
    let mapa: HashMap<NaiveDate, u64> = dias.iter().map(|d| (d.day, d.words)).collect();
    let c = cortes(dias);
    let palabras = |f: &NaiveDate| mapa.get(f).copied().unwrap_or(0);
    let fin_racha = if palabras(&hoy) > 0 { hoy } else { hoy - Days::new(1) };
    let inicio_racha = fin_racha - Days::new(racha.max(1) - 1);
    let p = ui.painter().clone();
    let (mut mes_previo, mut ultima_x) = (0, -100.0f32);
    for s in 0..SEMANAS {
        let base = inicio + Days::new(7 * s as u64);
        let x = izquierda + s as f32 * paso;
        if base.month() != mes_previo {
            if (s > 0 || base.day() < 15) && x - ultima_x > 34.0 && s < SEMANAS - 2 {
                p.text(r.min + vec2(x, 5.0), Align2::LEFT_CENTER, formato::mes_corto(base.month()), letra::normal(11.0), LUZ_MEDIA);
                ultima_x = x;
            }
            mes_previo = base.month();
        }
        for d in 0..7u64 {
            let f = base + Days::new(d);
            if f > hoy {
                continue;
            }
            let n = palabras(&f);
            let nivel = c.iter().filter(|k| n >= **k).count();
            let color = if n == 0 {
                gris(0.12)
            } else if racha > 0 && f >= inicio_racha && f <= fin_racha {
                con_opacidad(acento(), [0.55, 0.7, 0.85, 1.0][nivel])
            } else {
                gris([0.27, 0.43, 0.63, 0.92][nivel])
            };
            let sitio = r.min + vec2(x, arriba + d as f32 * paso);
            p.rect_filled(Rect::from_min_size(sitio, vec2(lado, lado)), 2.5, color);
        }
    }
    for (d, letra_) in [(0, t("L", "M")), (2, t("X", "W")), (4, t("V", "F"))] {
        let y = arriba + d as f32 * paso + lado / 2.0;
        p.text(r.min + vec2(0.0, y), Align2::LEFT_CENTER, letra_, letra::normal(11.0), LUZ_MEDIA);
    }
    let q = ui.interact(r, Id::unique("calendario"), Sense::hover());
    q.widget_info(|| {
        let usados = dias.iter().filter(|d| d.words > 0).count();
        let mut i = WidgetInfo::labeled(Role::Label, true, t("Calendario de uso del último año", "Usage calendar for the past year"));
        i.current_text_value = Some(format!("{usados} {} {racha}", t("días con dictados, racha de", "days with dictation, streak of")));
        i
    });
    let Some(raton) = q.hover_pos().map(|h| h - r.min).filter(|h| h.x >= izquierda && h.y >= arriba) else { return };
    let (s, d) = (((raton.x - izquierda) / paso) as i64, ((raton.y - arriba) / paso) as u64);
    let f = inicio + Days::new(7 * s as u64 + d);
    if s >= SEMANAS || d >= 7 || f > hoy {
        return;
    }
    let texto = format!("{} · {}", formato::dia_y_mes(f), formato::palabras(palabras(&f)));
    let g = letras(ui, &texto, letra::media(12.0), SERIGRAFIA);
    let ancho = g.size().x + 18.0;
    let centro = izquierda + s as f32 * paso + lado / 2.0;
    let x = (centro - ancho / 2.0).clamp(0.0, r.width() - ancho);
    let caja = Rect::from_min_size(r.min + vec2(x, arriba + d as f32 * paso - 32.0), vec2(ancho, 26.0));
    p.rect(caja, 6.0, LUZ, Stroke::NONE, egui::StrokeKind::Inside);
    p.galley(caja.min + vec2(9.0, 13.0 - g.size().y / 2.0), g, SERIGRAFIA);
}
