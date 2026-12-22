use crate::{
    interfaz::{
        aparato::{Vista, desplazar},
        dibujo::Icono,
        formato,
        piezas::*,
        tema::*,
    },
    orden::{Modelo, Orden},
    plataforma::teclas,
    teclado,
};
use egui::{Align2, Id, Rect, Stroke, StrokeKind, Ui, Role, pos2, vec2};
use gorrion_nucleo::{
    contrato::{Estado, Shortcut, ShortcutAction, ShortcutProblem},
    idioma::t,
};

fn titulo(a: ShortcutAction) -> &'static str {
    match a {
        ShortcutAction::Toggle => t("Activar y parar", "Start and stop"),
        ShortcutAction::Hold => t("Mantener para hablar", "Hold to talk"),
        ShortcutAction::Cancel => t("Cancelar", "Cancel"),
        ShortcutAction::AddToDictionary => t("Añadir la selección al diccionario", "Add selection to dictionary"),
        ShortcutAction::PasteLast => t("Pegar la última transcripción", "Paste last transcription"),
    }
}

const ORDEN: [ShortcutAction; 5] = [
    ShortcutAction::Toggle,
    ShortcutAction::Hold,
    ShortcutAction::Cancel,
    ShortcutAction::AddToDictionary,
    ShortcutAction::PasteLast,
];

fn limite(e: &Estado, a: ShortcutAction) -> Option<&'static str> {
    let c = &e.capabilities;
    match a {
        _ if !c.shortcuts => Some(t("Este escritorio no deja usar atajos en otras apps", "This desktop doesn’t allow shortcuts in other apps")),
        ShortcutAction::Hold if !c.hold => Some(t("Este escritorio no avisa al soltar la tecla", "This desktop doesn’t report key release")),
        ShortcutAction::Cancel if !c.cancel_key => Some(t("Este escritorio no lo permite. Usa la isla", "Not available on this desktop. Use the island")),
        ShortcutAction::AddToDictionary if !c.selection => {
            Some(t("Este escritorio no deja leer la selección", "This desktop doesn’t allow reading the selection"))
        }
        _ => None,
    }
}

fn aviso(p: ShortcutProblem) -> String {
    match p {
        ShortcutProblem::UsedBySystem if cfg!(windows) => t("Windows ya usa esta combinación", "Windows already uses this shortcut").into(),
        ShortcutProblem::UsedBySystem => t("El escritorio ya usa esta combinación", "The desktop already uses this shortcut").into(),
        ShortcutProblem::UsedByOtherApp => t("Otra app abierta ya usa esta combinación", "Another open app already uses this shortcut").into(),
        ShortcutProblem::Duplicated(a) => format!("{} {}", t("Ya está en", "Already used by"), titulo(a)),
        ShortcutProblem::Unsupported => t("Este escritorio no admite esta combinación", "This desktop doesn’t support this shortcut").into(),
    }
}

pub fn pintar(ui: &mut Ui, zona: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    let del_escritorio = e.capabilities.shortcuts_by_desktop;
    desplazar(ui, zona, "atajos", 0, |ui| {
        for a in ORDEN {
            let r = renglon(ui, 64.0);
            raya(ui, r);
            let nombre = titulo(a);
            let limite = limite(e, a);
            let debajo = limite.map(String::from).map(|x| (x, LUZ_MEDIA)).or_else(|| e.shortcut_problems.get(&a).map(|p| (aviso(*p), AVISO)));
            match &debajo {
                Some((x, tinta)) => {
                    escribir(ui, r.left_center() - vec2(0.0, 2.0), Align2::LEFT_BOTTOM, nombre, letra::normal(14.0), LUZ);
                    escribir(ui, r.left_center() + vec2(0.0, 2.0), Align2::LEFT_TOP, x, letra::normal(12.0), *tinta);
                }
                None => {
                    escribir(ui, r.left_center(), Align2::LEFT_CENTER, nombre, letra::normal(14.0), LUZ);
                }
            }
            if limite.is_some() {
                continue;
            }
            let puesto = e.shortcuts.get(&a);
            if v.f.capturando == Some(a) {
                capturar(ui, m, v, a, Rect::from_min_size(pos2(r.right() - 190.0, r.center().y - 17.0), vec2(190.0, 34.0)));
                continue;
            }
            let rotulo = e.shortcut_labels.get(&a).filter(|x| del_escritorio && !x.is_empty());
            let fichas = match (rotulo, puesto) {
                (Some(x), _) => vec![x.clone()],
                (None, Some(s)) if !del_escritorio => formato::teclas(s),
                _ => Vec::new(),
            };
            let vacio = t("Elegir atajo", "Set shortcut");
            let ancho = if fichas.is_empty() {
                letras(ui, vacio, letra::media(12.0), LUZ).size().x + 28.0
            } else {
                fichas.iter().map(|x| ancho_tecla(ui, x)).sum::<f32>() + 4.0 * (fichas.len() - 1) as f32 + 12.0
            };
            let mut d = Derecha::de(r, 12.0);
            let sitio = d.hueco(ancho);
            let caja = Rect::from_min_size(sitio - vec2(0.0, 19.0), vec2(ancho, 38.0));
            let q = pulsable(ui, caja, Id::unique(("atajo", a)), true);
            ui.painter().rect_filled(caja, 9.0, if q.hovered() { PANTALLA_ACTIVA } else { PANTALLA_ALTA });
            foco(ui, &q, caja, 9.0, LUZ_MEDIA);
            rotular(&q, Role::Button, true, &format!("{} {nombre}", t("Cambiar atajo de", "Change shortcut for")));
            if fichas.is_empty() {
                ui.painter().text(caja.center(), Align2::CENTER_CENTER, vacio, letra::media(12.0), LUZ);
            } else {
                let mut x = caja.left() + 6.0;
                for f in &fichas {
                    x += tecla(ui, pos2(x, caja.center().y), f) + 4.0;
                }
            }
            if ayuda(q, t("Cambiar", "Change")).clicked() {
                if del_escritorio {
                    m.ordenar(Orden::AtajosDelEscritorio);
                } else {
                    m.ordenar(Orden::CapturarAtajo(true));
                    teclado::vaciar();
                    v.f.capturando = Some(a);
                }
            }
            if puesto.is_some() && !del_escritorio {
                let nombre = format!("{} {nombre}", t("Quitar atajo de", "Remove shortcut for"));
                let b = Boton::icono(Icono::Equis, 11.0, &nombre).ayuda(t("Quitar", "Remove"));
                if d.boton(ui, Id::unique(("quitar", a)), b).clicked() {
                    m.ordenar(Orden::PonerAtajo(a, None));
                }
            }
        }
        if del_escritorio {
            let nombre = &e.capabilities.desktop;
            let titulo = format!("{} {nombre}", t("Los atajos se cambian en los ajustes de", "Shortcuts are changed in the settings of"));
            let r = fila(ui, &titulo, None);
            if Derecha::de(r, 0.0).boton(ui, Id::unique("del-escritorio"), Boton::texto(t("Abrir Ajustes", "Open Settings"))).clicked() {
                m.ordenar(Orden::AtajosDelEscritorio);
            }
        }
    });
}

fn capturar(ui: &mut Ui, m: &dyn Modelo, v: &mut Vista, a: ShortcutAction, r: Rect) {
    let id = Id::unique("captura");
    ui.memory_mut(|m| {
        m.request_focus(id);
        m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true });
    });
    let q = ui.interact(r, id, egui::Sense::click());
    rotular(&q, Role::Button, true, t("Pulsa las teclas del atajo nuevo", "Press the keys for the new shortcut"));
    let (mods, pulsadas) = teclado::recoger();
    let texto = formato::modificadores(mods).join(" + ");
    ui.painter().rect(r, 8.0, PANTALLA_ALTA, Stroke::new(1.5, acento()), StrokeKind::Inside);
    let visto = if texto.is_empty() { t("Pulsa las teclas", "Press the keys") } else { &texto };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, visto, letra::media(12.0), LUZ);
    let mut fin = q.clicked() || ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|p| r.contains(p)));
    let mut nuevo = None;
    for (codigo, modifiers) in pulsadas.into_iter().filter(|p| teclas::buscar(&p.0).is_some()) {
        let escape = codigo == "Escape";
        let funcion = codigo.len() > 1 && codigo.starts_with('F') && codigo[1..].parse::<u8>().is_ok();
        if escape && a != ShortcutAction::Cancel && !modifiers.any() {
            fin = true;
        } else if modifiers.ctrl || modifiers.alt || modifiers.meta || funcion || (escape && a == ShortcutAction::Cancel) {
            nuevo = Some(Shortcut { code: codigo, modifiers });
            fin = true;
        }
    }
    if fin {
        v.f.capturando = None;
        ui.memory_mut(|m| m.surrender_focus(id));
        if nuevo.is_some() {
            m.ordenar(Orden::PonerAtajo(a, nuevo));
        }
        m.ordenar(Orden::CapturarAtajo(false));
        ui.ctx().request_repaint();
    }
}
