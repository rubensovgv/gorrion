use crate::{
    interfaz::{
        aparato::{Vista, desplazar},
        dibujo::{aro, Icono, icono},
        formato,
        piezas::*,
        tema::*,
    },
    orden::{Modelo, Orden, clave_sirve, elegir},
};
use egui::{Align2, Id, Key, Rect, Stroke, Ui, WidgetInfo, Role, pos2, vec2};
use gorrion_nucleo::{
    contrato::{APIKeyState, APIProvider, EngineID, Estado, ModelState},
    idioma::t,
};

const APIS: [(EngineID, u8, u8, bool); 7] = [
    (EngineID::GroqTurbo, 5, 3, true),
    (EngineID::GroqLarge, 4, 3, false),
    (EngineID::OpenAI, 2, 4, true),
    (EngineID::Gemini, 4, 5, true),
    (EngineID::ElevenLabs, 3, 5, true),
    (EngineID::Deepgram, 5, 3, true),
    (EngineID::Mistral, 3, 5, true),
];

fn pagina_de_claves(p: APIProvider) -> &'static str {
    match p {
        APIProvider::Groq => "https://console.groq.com/keys",
        APIProvider::OpenAI => "https://platform.openai.com/api-keys",
        APIProvider::ElevenLabs => "https://elevenlabs.io/app/settings/api-keys",
        APIProvider::Gemini => "https://aistudio.google.com/apikey",
        APIProvider::Deepgram => "https://console.deepgram.com",
        APIProvider::Mistral => "https://console.mistral.ai/api-keys",
    }
}

fn clave_de(p: APIProvider) -> String {
    format!("{}{}{}", t("Clave de ", ""), p.name(), t("", " key"))
}

pub fn pintar(ui: &mut Ui, zona: Rect, m: &dyn Modelo, e: &Estado, v: &mut Vista) {
    desplazar(ui, zona, "modelos", 0, |ui| {
        grupo(ui, t("Locales", "Local"));
        ui.add_space(6.0);
        for i in &e.models {
            local(ui, m, e, i);
        }
        ui.add_space(30.0);
        grupo(ui, "API");
        ui.add_space(6.0);
        for api in APIS {
            nube(ui, m, e, v, api);
        }
        ui.add_space(18.0);
        reserva(ui, m, e);
        let r = fila(ui, t("Si todo falla en local, usar una API", "If everything local fails, use an API"), None);
        let rotulo = t("Usar una API si todo falla en local", "Use an API if everything local fails");
        if Derecha::de(r, 0.0).interruptor(ui, Id::unique("por-api"), e.settings.rescue_with_api, rotulo) {
            m.ordenar(Orden::Ajustar(Box::new(|a| a.rescue_with_api = !a.rescue_with_api)));
        }
    });
}

fn reserva(ui: &mut Ui, m: &dyn Modelo, e: &Estado) {
    let puestos: Vec<EngineID> =
        EngineID::LOCAL.into_iter().filter(|k| e.models.iter().any(|i| i.id == *k && i.state == ModelState::Installed)).collect();
    let mut opciones: Vec<(Option<EngineID>, String)> = puestos
        .iter()
        .enumerate()
        .map(|(i, k)| (Some(*k), format!("{}{}", formato::motor(*k), if i == 0 { t(" (recomendado)", " (recommended)") } else { "" })))
        .collect();
    opciones.push((None, t("Ninguno", "None").into()));
    let s = &e.settings;
    let valor = s.fallback_enabled.then(|| s.fallback_engine.filter(|k| puestos.contains(k)).or(puestos.first().copied())).flatten();
    let r = fila(ui, t("Si un modelo falla, usar", "If a model fails, use"), None);
    let rotulo = t("Motor de reserva", "Fallback engine");
    let nuevo =
        Derecha::de(r, 0.0).selector(ui, Id::unique("reserva"), rotulo, &opciones, &valor, valor.map(formato::motor), !puestos.is_empty());
    if let Some(k) = nuevo {
        m.ordenar(Orden::Ajustar(Box::new(move |a| {
            a.fallback_enabled = k.is_some();
            if k.is_some() {
                a.fallback_engine = k;
            }
        })));
    }
}

struct Linea<'a> {
    id: EngineID,
    nombre: &'a str,
    pagina: Option<&'a str>,
    velocidad: u8,
    precision: u8,
    usable: bool,
    raya: bool,
}

fn linea(ui: &mut Ui, m: &dyn Modelo, e: &Estado, l: Linea) -> (Derecha, f32) {
    let r = renglon(ui, 50.0);
    let elegido = e.settings.engine == l.id;
    let c = r.left_center();
    let tinta = if l.usable || elegido { LUZ } else { LUZ_MEDIA };
    let g = letras(ui, l.nombre, letra::normal(14.0), tinta);
    let zona = Rect::from_min_max(pos2(r.left(), c.y - 14.0), pos2(r.left() + 27.0 + g.size().x, c.y + 14.0));
    let q = pulsable(ui, zona, Id::unique(("elegir", l.id)), l.usable);
    rotular_elegido(&q, Role::RadioButton, elegido, l.nombre);
    foco(ui, &q, zona, 5.0, LUZ_MEDIA);
    let boton = c + vec2(7.5, 0.0);
    if elegido {
        aro(ui.painter(), boton, 5.0, Stroke::new(5.0, acento()));
    } else {
        aro(ui.painter(), boton, 6.875, Stroke::new(1.25, LUZ_BAJA));
    }
    let mut fin = zona.right();
    ui.painter().galley(pos2(r.left() + 27.0, c.y - g.size().y / 2.0), g, tinta);
    if q.clicked() {
        elegir(m, l.id);
    }
    if let Some(pagina) = l.pagina {
        let z = Rect::from_center_size(pos2(fin + 14.0 + 5.0, c.y), vec2(24.0, 28.0));
        let q = pulsable(ui, z, Id::unique(("pagina", l.id)), true);
        rotular(&q, Role::Link, true, &format!("{} {} {}", t("Ver", "View"), l.nombre, t("en Hugging Face", "on Hugging Face")));
        icono(ui.painter(), Icono::Fuera, z.center(), 11.0, 1.2, if q.hovered() { LUZ } else { LUZ_MEDIA });
        foco(ui, &q, z, 5.0, LUZ_MEDIA);
        if ayuda(q, t("Ver en Hugging Face", "View on Hugging Face")).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(pagina));
        }
        fin += 24.0;
    }
    let mut x = r.right();
    for (nombre, n) in [(t("Precisión", "Accuracy"), l.precision), (t("Velocidad", "Speed"), l.velocidad)] {
        x -= 58.0;
        let z = Rect::from_min_size(pos2(x, c.y - 11.65), vec2(58.0, 23.3));
        ui.painter().text(z.min, Align2::LEFT_TOP, nombre, letra::normal(11.0), LUZ_MEDIA);
        for i in 0..5u8 {
            let b = Rect::from_min_size(pos2(x + 11.0 * f32::from(i), z.bottom() - 4.0), vec2(8.0, 4.0));
            ui.painter().rect_filled(b, 0.0, if i < n { LUZ } else { APAGADA });
        }
        let q = ui.interact(z, Id::unique(("medida", l.id, nombre)), egui::Sense::hover());
        rotular(&q, Role::Label, true, &format!("{nombre} {n} {}", t("de 5", "out of 5")));
        x -= 14.0;
    }
    if l.raya {
        raya(ui, r);
    }
    (Derecha { x, y: c.y, aire: 14.0 }, fin)
}

fn local(ui: &mut Ui, m: &dyn Modelo, e: &Estado, i: &gorrion_nucleo::contrato::ModelInfo) {
    let usable = i.state == ModelState::Installed;
    let l = Linea { id: i.id, nombre: i.name, pagina: Some(i.page), velocidad: i.speed, precision: i.accuracy, usable, raya: true };
    let (mut d, izquierda) = linea(ui, m, e, l);
    let id = Id::unique(("instalar", i.id));
    match &i.state {
        ModelState::NotInstalled => {
            if d.boton(ui, id, Boton::texto(&format!("{} {}", t("Descargar", "Download"), formato::tamano(i.size)))).clicked() {
                m.ordenar(Orden::Instalar(i.id));
            }
        }
        ModelState::FoundOnDisk(_) => {
            if d.boton(ui, id, Boton::texto(t("Usar el que ya tienes", "Use the one you have"))).clicked() {
                m.ordenar(Orden::Instalar(i.id));
            }
        }
        ModelState::Downloading(p) => {
            d.aire = 10.0;
            if d.boton(ui, id, Boton::icono(Icono::Equis, 11.0, t("Parar descarga", "Stop download"))).clicked() {
                m.ordenar(Orden::CancelarDescarga(i.id));
            }
            let porcentaje = (p * 100.0) as u32;
            let sitio = d.hueco(42.0);
            escribir(ui, sitio + vec2(42.0, 0.0), Align2::RIGHT_CENTER, &format!("{porcentaje} %"), letra::pixel(13.0), LUZ);
            let sitio = d.hueco(16.0 * 7.0 - 3.0);
            for n in 0..16 {
                let b = Rect::from_min_size(sitio + vec2(7.0 * n as f32, -5.0), vec2(4.0, 10.0));
                ui.painter().rect_filled(b, 0.0, if f64::from(n) / 16.0 < *p { acento() } else { APAGADA });
            }
            let z = Rect::from_min_size(sitio - vec2(0.0, 5.0), vec2(109.0, 10.0));
            ui.interact(z, id.with("barra"), egui::Sense::hover()).widget_info(|| {
                let mut i = WidgetInfo::labeled(Role::ProgressIndicator, true, t("Descarga", "Download"));
                i.current_text_value = Some(format!("{porcentaje} {}", t("por ciento", "percent")));
                i
            });
        }
        ModelState::Verifying => {
            d.texto(ui, t("Comprobando", "Checking"), letra::normal(12.0), LUZ_MEDIA);
        }
        ModelState::Installed => {
            let nombre = format!("{} {}", t("Borrar", "Delete"), i.name);
            let b = Boton::icono(Icono::Papelera, 14.0, &nombre).ayuda(t("Borrar de este equipo", "Delete from this computer"));
            if d.boton(ui, id, b).clicked() {
                m.ordenar(Orden::Desinstalar(i.id));
            }
        }
        ModelState::Failed(motivo) => {
            d.aire = 10.0;
            if d.boton(ui, id, Boton::texto(t("Volver a descargar", "Download again"))).clicked() {
                m.ordenar(Orden::Instalar(i.id));
            }
            let r = escribir_corto(ui, pos2(d.x, d.y), Align2::RIGHT_CENTER, motivo, letra::normal(12.0), AVISO, d.x - izquierda - 8.0);
            ayuda(ui.interact(r, id.with("motivo"), egui::Sense::hover()), motivo);
        }
    }
}

fn nube(ui: &mut Ui, m: &dyn Modelo, e: &Estado, v: &mut Vista, (id, velocidad, precision, lleva_clave): (EngineID, u8, u8, bool)) {
    let Some(p) = id.provider() else { return };
    let estado = e.api_keys.get(&p).copied().unwrap_or_default();
    let abierta = lleva_clave && v.f.proveedor == Some(p);
    let l = Linea { id, nombre: formato::motor(id), pagina: None, velocidad, precision, usable: clave_sirve(estado), raya: !abierta };
    let (mut d, _) = linea(ui, m, e, l);
    if lleva_clave && !abierta {
        let quien = Id::unique(("clave", p));
        let abrir = match estado {
            APIKeyState::Missing => d.boton(ui, quien, Boton::texto(t("Poner clave", "Add key"))).clicked(),
            APIKeyState::Invalid => {
                let r = d.boton(ui, quien, Boton::texto(t("Cambiar clave", "Change key"))).clicked();
                d.texto(ui, t("Clave rechazada", "Key rejected"), letra::normal(12.0), AVISO);
                r
            }
            APIKeyState::Checking => {
                d.texto(ui, t("Comprobando", "Checking"), letra::normal(12.0), LUZ_MEDIA);
                false
            }
            APIKeyState::Unverified | APIKeyState::Valid => {
                let r = d.boton(ui, quien, Boton::icono(Icono::Llave, 14.0, &clave_de(p)).ayuda(t("Clave", "Key"))).clicked();
                if estado == APIKeyState::Unverified {
                    d.texto(ui, t("Clave sin comprobar", "Key not checked"), letra::normal(12.0), LUZ_MEDIA);
                }
                r
            }
        };
        if abrir {
            v.f.clave.clear();
            v.f.proveedor = Some(p);
            ui.memory_mut(|m| m.request_focus(Id::unique("clave-nueva")));
        }
    }
    if abierta {
        editor(ui, m, v, p, estado);
    }
}

fn editor(ui: &mut Ui, m: &dyn Modelo, v: &mut Vista, p: APIProvider, estado: APIKeyState) {
    let r = renglon(ui, 46.0);
    raya(ui, r);
    let mut d = Derecha { x: r.right(), y: r.top() + 16.0, aire: 8.0 };
    let mut cerrar = d.boton(ui, Id::unique("cerrar-clave"), Boton::icono(Icono::Equis, 11.0, t("Cerrar", "Close"))).clicked();
    cerrar |= ui.input(|i| i.key_pressed(Key::Escape));
    if estado == APIKeyState::Missing {
        if d.boton(ui, Id::unique("crear-clave"), Boton::texto(t("Crear una", "Create one")).peso(Peso::Mudo)).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(pagina_de_claves(p)));
        }
    } else if d.boton(ui, Id::unique("quitar-clave"), Boton::texto(t("Quitar", "Remove")).peso(Peso::Mudo)).clicked() {
        m.ordenar(Orden::QuitarClave(p));
        cerrar = true;
    }
    let limpia = v.f.clave.trim().to_string();
    let b = Boton::texto(t("Guardar", "Save")).peso(Peso::Principal).activa(!limpia.is_empty());
    let mut guardar = d.boton(ui, Id::unique("guardar-clave"), b).clicked();
    let campo = Rect::from_min_max(pos2(r.left() + 27.0, r.top()), pos2(d.x, r.top() + 32.0));
    guardar |= Campo::nuevo(&clave_de(p)).secreto().poner(ui, Id::unique("clave-nueva"), campo, &mut v.f.clave).1;
    if guardar && !limpia.is_empty() {
        m.ordenar(Orden::PonerClave(p, limpia));
        cerrar = true;
    }
    if cerrar {
        v.f.clave.clear();
        v.f.proveedor = None;
    }
}
