use super::{
    aparato::{animar, boca},
    dibujo::{aro, Icono, arco, barra, icono, tapar_esquinas},
    formato,
    piezas::*,
    tema::*,
};
use crate::orden::{Modelo, Orden};
use egui::{Align2, Color32, CornerRadius, FontId, Galley, Id, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2, Role, pos2, vec2};
use gorrion_nucleo::{
    contrato::{DictationPhase, EngineID, Estado, Notice, RescueReason, Unpasted},
    idioma::t,
};
use std::{f32::consts::PI, sync::Arc};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estilo {
    Consola,
    Minima,
    Larga,
    Circulo,
    Gorrion,
    Onda,
}

impl Estilo {
    pub const TODOS: [Self; 6] = [Self::Consola, Self::Minima, Self::Larga, Self::Circulo, Self::Gorrion, Self::Onda];

    pub fn clave(self) -> &'static str {
        ["consola", "minima", "larga", "circulo", "gorrion", "onda"][self as usize]
    }

    pub fn de(s: &str) -> Self {
        Self::TODOS.into_iter().find(|e| e.clave() == s).unwrap_or(Self::Consola)
    }

    pub fn suelta(self) -> bool {
        matches!(self, Self::Gorrion | Self::Onda)
    }

    fn alto(self) -> f32 {
        [40.0, 26.0, 18.0, 48.0, 56.0, 34.0][self as usize]
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Consola => t("Consola", "Console"),
            Self::Minima => t("Mínima", "Minimal"),
            Self::Larga => t("Larga", "Long"),
            Self::Circulo => t("Círculo", "Circle"),
            Self::Gorrion => t("Gorrión", "Sparrow"),
            Self::Onda => t("Onda", "Wave"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pulso {
    Espera,
    Graba(f64),
    Trabaja(f64),
    Listo,
}

pub type Voz<'a> = &'a dyn Fn(usize) -> Vec<f32>;

#[derive(Clone, Debug, Default)]
pub struct EstadoIsla {
    pub aviso: Option<Notice>,
    pub ultimo: Option<Notice>,
    pub sin_senal: bool,
    pub atrasado: bool,
    pub encima: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accion {
    Cancelar,
    Terminar,
    Recuperar(Uuid),
    Ver(Uuid),
    Cerrar,
}

enum Trozo {
    Texto(Arc<Galley>, f32),
    Onda(f32, f32),
    Puntos(f32, f64),
    Punto(Color32),
    Hecho,
    Linea(Color32),
}

impl Trozo {
    fn ancho(&self, e: f32) -> f32 {
        match self {
            Self::Texto(g, minimo) => g.size().x.max(minimo * e),
            Self::Onda(w, _) | Self::Puntos(w, _) => w * e,
            Self::Punto(_) => 7.0 * e,
            Self::Hecho => 10.0 * e,
            Self::Linea(_) => 236.0 * e,
        }
    }
}

enum Rotulo {
    Icono(Icono),
    Texto(&'static str),
}

struct Mando {
    accion: Accion,
    rotulo: Rotulo,
    nombre: &'static str,
    principal: bool,
    activa: bool,
}

enum Fondo {
    Consola,
    Capsula,
    Ninguno,
}

enum Cuerpo {
    Trozos(Vec<Trozo>, f32),
    Circulo,
    Gorrion(bool),
    Onda,
}

pub struct Isla {
    pub tam: Vec2,
    pub rotulo: String,
    fondo: Fondo,
    cuerpo: Cuerpo,
    antes: Option<Mando>,
    mandos: Vec<Mando>,
    pulso: Pulso,
    e: f32,
    parada: bool,
    ritmo: f32,
}

fn pixel(e: f32) -> FontId {
    letra::pixel(11.0 * e)
}

fn lado_de(i: Icono) -> f32 {
    if i == Icono::Equis { 9.6 } else { 11.0 }
}

fn nube(e: Option<EngineID>) -> Option<&'static str> {
    e.filter(|m| m.is_cloud()).map(formato::motor)
}

pub fn pulso_de(e: &Estado, i: &EstadoIsla) -> Pulso {
    match e.phase {
        DictationPhase::Starting => Pulso::Espera,
        DictationPhase::Recording { since, .. } => Pulso::Graba(since.elapsed().as_secs_f64()),
        DictationPhase::Transcribing { since, .. } => Pulso::Trabaja(since.elapsed().as_secs_f64()),
        DictationPhase::Idle if i.aviso.is_some() || i.ultimo.is_some() => Pulso::Listo,
        DictationPhase::Idle => Pulso::Espera,
    }
}

// CRÍTICO: las islas ligeras no tienen texto; lo que hay que leer (fallos, micro sin señal, audio enviado a una API) sale siempre escrito.
fn pide_texto(e: &Estado, i: &EstadoIsla) -> bool {
    match e.phase {
        DictationPhase::Starting | DictationPhase::Recording { .. } => i.sin_senal,
        DictationPhase::Transcribing { .. } => e.rescue.is_some(),
        DictationPhase::Idle => match i.aviso.as_ref().or(i.ultimo.as_ref()) {
            Some(Notice::Delivered { pasted: true, fallback: None, incomplete: false, .. }) | None => false,
            Some(_) => true,
        },
    }
}

fn linea(ui: &Ui, a: &str, resto: &[(&str, Color32)]) -> Vec<Trozo> {
    let mut hueco: f32 = 300.0;
    let mut v = Vec::new();
    let partes = std::iter::once((a, LUZ, pixel(1.0))).chain(resto.iter().map(|(s, c)| (*s, *c, letra::normal(11.0))));
    for (s, color, letra) in partes {
        if hueco < 12.0 {
            break;
        }
        let g = parrafo(ui, s, letra, color, hueco, 1, 0.0);
        hueco -= g.size().x + 6.0;
        v.push(Trozo::Texto(g, 0.0));
    }
    v
}

fn contenido(ui: &Ui, e: &Estado, i: &EstadoIsla) -> (Vec<Trozo>, f32) {
    let texto = |s: &str, letra: FontId, c| Trozo::Texto(letras(ui, s, letra, c), 0.0);
    let sin_senal = t("El micro no da señal", "No signal from the mic");
    match e.phase {
        DictationPhase::Starting => (linea(ui, if i.sin_senal { sin_senal } else { t("Abriendo micro", "Opening mic") }, &[]), 6.0),
        DictationPhase::Recording { since, .. } => {
            let g = letras(ui, &formato::reloj(since.elapsed().as_secs_f64()), pixel(1.0), LUZ);
            let resto = if i.sin_senal { texto(sin_senal, letra::normal(11.0), AVISO) } else { Trozo::Onda(48.0, 22.0) };
            (vec![Trozo::Texto(g, 24.0), resto], 7.0)
        }
        DictationPhase::Transcribing { since, engine } => {
            let mut v = Vec::new();
            match e.rescue {
                Some(RescueReason::Limit) => {
                    v.push(texto(t("Límite de la API", "API limit"), pixel(1.0), LUZ));
                    let sigue = if engine.is_cloud() { t("esperando", "waiting") } else { t("sigo en local", "using this computer") };
                    v.push(texto(sigue, letra::normal(11.0), LUZ_MEDIA));
                }
                Some(RescueReason::Failed) => {
                    v.push(texto(t("Ha fallado", "It failed"), pixel(1.0), AVISO));
                    v.push(texto(t("Retranscribiendo", "Transcribing again"), pixel(1.0), LUZ));
                    // CRÍTICO: si el audio sale del equipo por un rescate, la isla lo dice siempre, aunque haya otro aviso delante.
                    v.extend(nube(Some(engine)).map(|n| texto(n, letra::normal(11.0), LUZ_MEDIA)));
                }
                None => v.push(texto(t("Transcribiendo", "Transcribing"), pixel(1.0), LUZ)),
            }
            v.push(Trozo::Puntos(40.0, since.elapsed().as_secs_f64()));
            (v, 7.0)
        }
        DictationPhase::Idle => (i.aviso.as_ref().or(i.ultimo.as_ref()).map(|n| mensaje(ui, n, i.atrasado)).unwrap_or_default(), 6.0),
    }
}

fn mensaje(ui: &Ui, n: &Notice, atrasado: bool) -> Vec<Trozo> {
    // CRÍTICO: un aviso atrasado no puede decir «pega con Ctrl+V», porque el portapapeles ya puede tener otro dictado.
    let copiado = if atrasado { t("Sin pegar", "Not pasted") } else { t("Copiado", "Copied") };
    let con_nube = |a: &str, b: (&str, Color32), e: Option<EngineID>| {
        let mut v = vec![b];
        v.extend(nube(e).map(|n| (n, LUZ_MEDIA)));
        linea(ui, a, &v)
    };
    match n {
        Notice::Delivered { words, pasted, fallback, incomplete: true, .. } => {
            let a = if *pasted { formato::palabras(*words as u64) } else { copiado.into() };
            con_nube(&a, (t("revisa el texto", "check the text"), AVISO), *fallback)
        }
        Notice::Delivered { words, pasted: true, fallback, .. } => {
            let b: Vec<_> = fallback.map(|m| (formato::motor(m), LUZ_MEDIA)).into_iter().collect();
            linea(ui, &formato::palabras(*words as u64), &b)
        }
        Notice::Delivered { reason, fallback, .. } => {
            let b = match reason {
                _ if atrasado => t("está en Historial", "it’s in History"),
                Some(Unpasted::Elevated) => t("app de administrador, pega con Ctrl+V", "admin app, paste with Ctrl+V"),
                _ => t("pega con Ctrl+V", "paste with Ctrl+V"),
            };
            con_nube(copiado, (b, LUZ_MEDIA), *fallback)
        }
        Notice::Cancelled(_) => linea(ui, t("Cancelado", "Cancelled"), &[]),
        Notice::NoSpeech => linea(ui, t("No se oye voz", "No speech heard"), &[]),
        Notice::NoMicrophoneSignal => linea(ui, t("El micro no da señal", "No signal from the mic"), &[]),
        Notice::Failed { entry, message, api } => {
            let b: Vec<_> = nube(*api).map(|n| (n, LUZ_MEDIA)).into_iter().collect();
            linea(ui, if entry.is_some() { t("Audio guardado", "Audio saved") } else { message }, &b)
        }
        Notice::AddedToDictionary(p) => linea(ui, t("Añadido", "Added"), &[(p, LUZ_MEDIA)]),
        Notice::AlreadyInDictionary(p) => linea(ui, t("Ya estaba", "Already there"), &[(p, LUZ_MEDIA)]),
        Notice::NothingSelected => linea(ui, t("Selecciona antes una palabra", "Select a word first"), &[]),
    }
}

fn cancelar() -> Mando {
    let nombre = t("Cancelar", "Cancel");
    Mando { accion: Accion::Cancelar, rotulo: Rotulo::Icono(Icono::Equis), nombre, principal: false, activa: true }
}

fn terminar(activa: bool) -> Mando {
    let nombre = t("Terminar y transcribir", "Finish and transcribe");
    Mando { accion: Accion::Terminar, rotulo: Rotulo::Icono(Icono::Visto), nombre, principal: true, activa }
}

fn mandos(e: &Estado, i: &EstadoIsla, consola: bool) -> Vec<Mando> {
    let texto = |accion, nombre, principal| Mando { accion, rotulo: Rotulo::Texto(nombre), nombre, principal, activa: true };
    let graba = matches!(e.phase, DictationPhase::Recording { .. });
    if e.phase != DictationPhase::Idle {
        let mut v = vec![cancelar()];
        if graba || consola {
            v.push(terminar(graba));
        }
        return v;
    }
    match i.aviso.as_ref().or(i.ultimo.as_ref()) {
        Some(Notice::Cancelled(id)) => vec![texto(Accion::Recuperar(*id), t("Recuperar", "Recover"), true)],
        Some(Notice::Failed { entry: Some(id), .. }) => {
            let mut v = vec![texto(Accion::Ver(*id), t("Ver", "View"), false), texto(Accion::Recuperar(*id), t("Transcribir", "Transcribe"), true)];
            if consola {
                v.reverse();
            }
            v
        }
        _ => {
            let nombre = t("Cerrar", "Close");
            vec![Mando { accion: Accion::Cerrar, rotulo: Rotulo::Icono(Icono::Equis), nombre, principal: false, activa: true }]
        }
    }
}

fn rotulo(e: &Estado, i: &EstadoIsla) -> String {
    match (&e.phase, i.aviso.as_ref().or(i.ultimo.as_ref())) {
        (DictationPhase::Starting, _) => t("Abriendo micro", "Opening mic").into(),
        (DictationPhase::Recording { .. }, _) if i.sin_senal => {
            t("Grabando. El micro no da señal", "Recording. No signal from the mic").into()
        }
        (DictationPhase::Recording { .. }, _) => t("Grabando", "Recording").into(),
        (DictationPhase::Transcribing { .. }, _) => t("Transcribiendo", "Transcribing").into(),
        (_, Some(Notice::Delivered { words, .. })) => formato::palabras(*words as u64),
        _ => "Gorrión".into(),
    }
}

impl Isla {
    pub fn componer(ui: &Ui, e: &Estado, i: &EstadoIsla) -> Self {
        let estilo = Estilo::de(&e.settings.hud_style);
        let pulso = pulso_de(e, i);
        let marcha = e.phase != DictationPhase::Idle;
        let graba = matches!(pulso, Pulso::Graba(_));
        let mut isla = if estilo == Estilo::Consola {
            let (trozos, aire) = contenido(ui, e, i);
            Self::nueva(Fondo::Consola, Cuerpo::Trozos(trozos, aire), pulso, 1.0).con(None, mandos(e, i, true))
        } else if pide_texto(e, i) {
            let (trozos, aire) = contenido(ui, e, i);
            Self::nueva(Fondo::Capsula, Cuerpo::Trozos(trozos, aire), pulso, 1.0).con(None, mandos(e, i, false))
        } else {
            let abierta = i.encima && marcha;
            let mut isla = Self::ligera(ui, estilo, pulso, e.settings.dark_bird && !abierta, 1.0);
            if abierta {
                isla.fondo = Fondo::Capsula;
                isla = isla.con(Some(cancelar()), vec![terminar(graba)]);
            }
            isla
        };
        isla.rotulo = rotulo(e, i);
        isla.medir(ui, estilo);
        isla
    }

    pub fn muestra(ui: &Ui, estilo: Estilo, pulso: Pulso, negro: bool, e: f32) -> Self {
        let mut isla = if estilo == Estilo::Consola {
            let texto = |s: &str, minimo| Trozo::Texto(letras(ui, s, pixel(e), LUZ), minimo);
            let trozos = match pulso {
                Pulso::Graba(s) => vec![texto(&formato::reloj(s), 24.0), Trozo::Onda(48.0, 22.0)],
                Pulso::Trabaja(s) => vec![texto(t("Transcribiendo", "Transcribing"), 0.0), Trozo::Puntos(40.0, s)],
                _ => vec![texto(&formato::palabras(12), 0.0)],
            };
            let mut mandos = vec![cancelar()];
            if pulso != Pulso::Listo {
                mandos.push(terminar(matches!(pulso, Pulso::Graba(_))));
            }
            Self::nueva(Fondo::Consola, Cuerpo::Trozos(trozos, 7.0), pulso, e).con(None, mandos)
        } else {
            Self::ligera(ui, estilo, pulso, negro, e)
        };
        isla.medir(ui, estilo);
        isla
    }

    fn nueva(fondo: Fondo, cuerpo: Cuerpo, pulso: Pulso, e: f32) -> Self {
        Self { tam: Vec2::ZERO, rotulo: String::new(), fondo, cuerpo, antes: None, mandos: Vec::new(), pulso, e, parada: false, ritmo: 1.0 }
    }

    fn con(mut self, antes: Option<Mando>, mandos: Vec<Mando>) -> Self {
        self.antes = antes;
        self.mandos = mandos;
        self
    }

    pub fn suelta(&self) -> bool {
        matches!(self.fondo, Fondo::Ninguno)
    }

    pub fn parada(mut self, si: bool) -> Self {
        self.parada = si;
        self
    }

    pub fn ritmo(mut self, factor: f32) -> Self {
        self.ritmo = factor;
        self
    }

    fn ligera(ui: &Ui, estilo: Estilo, pulso: Pulso, negro: bool, e: f32) -> Self {
        let cuerpo = match (estilo, pulso) {
            (Estilo::Circulo, _) => Cuerpo::Circulo,
            (Estilo::Gorrion, _) => Cuerpo::Gorrion(negro),
            (Estilo::Onda, _) => Cuerpo::Onda,
            (Estilo::Larga, Pulso::Graba(_)) => Cuerpo::Trozos(vec![Trozo::Onda(236.0, 10.0)], 0.0),
            (Estilo::Larga, Pulso::Trabaja(s)) => Cuerpo::Trozos(vec![Trozo::Puntos(236.0, s)], 0.0),
            (Estilo::Larga, Pulso::Listo) => Cuerpo::Trozos(vec![Trozo::Linea(acento())], 0.0),
            (Estilo::Larga, Pulso::Espera) => Cuerpo::Trozos(vec![Trozo::Linea(LUZ_BAJA)], 0.0),
            (_, Pulso::Graba(s)) => {
                let g = letras(ui, &formato::reloj(s), pixel(e), LUZ);
                Cuerpo::Trozos(vec![Trozo::Punto(acento()), Trozo::Texto(g, 0.0)], 7.0)
            }
            (_, Pulso::Trabaja(s)) => Cuerpo::Trozos(vec![Trozo::Puntos(34.0, s)], 0.0),
            (_, Pulso::Listo) => Cuerpo::Trozos(vec![Trozo::Hecho], 0.0),
            (_, Pulso::Espera) => Cuerpo::Trozos(vec![Trozo::Punto(LUZ_BAJA)], 0.0),
        };
        Self::nueva(if estilo.suelta() { Fondo::Ninguno } else { Fondo::Capsula }, cuerpo, pulso, e)
    }

    fn cuerpo_ancho(&self) -> f32 {
        let e = self.e;
        match &self.cuerpo {
            Cuerpo::Trozos(v, aire) => v.iter().map(|t| t.ancho(e)).sum::<f32>() + aire * e * v.len().saturating_sub(1) as f32,
            Cuerpo::Circulo => 48.0 * e,
            Cuerpo::Gorrion(_) => 56.0 * e,
            Cuerpo::Onda => 132.0 * e,
        }
    }

    fn mando_ancho(&self, ui: &Ui, m: &Mando) -> f32 {
        let consola = matches!(self.fondo, Fondo::Consola);
        match m.rotulo {
            Rotulo::Icono(_) if consola => 26.0 * self.e + if self.mandos.len() > 1 { 0.5 * self.e } else { 0.0 },
            Rotulo::Icono(_) => 24.0 * self.e,
            Rotulo::Texto(s) => letras(ui, s, letra::media(11.0 * self.e), LUZ).size().x + if consola { 18.0 } else { 20.0 } * self.e,
        }
    }

    fn mandos_ancho(&self, ui: &Ui) -> f32 {
        let consola = matches!(self.fondo, Fondo::Consola);
        let entre = if consola { 1.0 } else { 4.0 } * self.e;
        let suma: f32 = self.mandos.iter().map(|m| self.mando_ancho(ui, m)).sum();
        suma + entre * self.mandos.len().saturating_sub(1) as f32 + if consola { 2.0 * self.e } else { 0.0 }
    }

    fn medir(&mut self, ui: &Ui, estilo: Estilo) {
        let e = self.e;
        let w = self.cuerpo_ancho();
        let escrita = !self.mandos.is_empty() && self.antes.is_none();
        self.tam = match self.fondo {
            Fondo::Consola => vec2((w + (12.0 + 51.0) * e + self.mandos_ancho(ui)).max(194.0 * e), 40.0 * e),
            _ if escrita => vec2(w + (14.0 + 8.0 + 5.0) * e + self.mandos_ancho(ui), 34.0 * e),
            _ if self.antes.is_some() => vec2(self.margen(estilo) * 2.0 + w + (10.0 + 16.0 + 48.0) * e, estilo.alto().max(34.0) * e),
            _ => vec2((w + 2.0 * self.margen(estilo)).max(if estilo == Estilo::Minima { 26.0 * e } else { 0.0 }), estilo.alto() * e),
        };
    }

    fn margen(&self, estilo: Estilo) -> f32 {
        self.e * match estilo {
            Estilo::Minima => 10.0,
            Estilo::Larga => 12.0,
            _ => 0.0,
        }
    }

    pub fn pintar(&self, ui: &Ui, origen: Pos2, voz: Voz, clave: Option<Id>) -> Option<Accion> {
        let e = self.e;
        let r = Rect::from_min_size(origen, self.tam);
        if let Some(id) = clave {
            let q = ui.interact(r, id.with("cuerpo"), egui::Sense::hover());
            rotular(&q, Role::Label, true, &self.rotulo);
        }
        if matches!(self.fondo, Fondo::Consola) {
            return self.consola(ui, r, voz, clave);
        }
        let p = ui.painter();
        if matches!(self.fondo, Fondo::Capsula) {
            barra(p, r, r.height() / 2.0, gris(0.2));
            barra(p, r.shrink(1.0), r.height() / 2.0 - 1.0, PANTALLA);
        }
        let w = self.cuerpo_ancho();
        let mut hecho = None;
        let x = match (&self.antes, self.mandos.is_empty()) {
            (Some(m), _) => {
                let izquierda = Rect::from_center_size(pos2(r.left() + 17.0 * e, r.center().y), Vec2::splat(24.0 * e));
                let derecha = Rect::from_center_size(pos2(r.right() - 17.0 * e, r.center().y), Vec2::splat(24.0 * e));
                hecho = hecho.or(self.boton(ui, izquierda, m, clave));
                hecho = hecho.or(self.boton(ui, derecha, &self.mandos[0], clave));
                r.center().x - w / 2.0
            }
            (None, false) => {
                let mut x = r.right() - 5.0 * e;
                for m in self.mandos.iter().rev() {
                    let ancho = self.mando_ancho(ui, m);
                    let caja = Rect::from_min_size(pos2(x - ancho, r.center().y - 12.0 * e), vec2(ancho, 24.0 * e));
                    hecho = hecho.or(self.boton(ui, caja, m, clave));
                    x -= ancho + 4.0 * e;
                }
                r.left() + 14.0 * e
            }
            _ => r.center().x - w / 2.0,
        };
        self.cuerpo(ui, Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height())), voz);
        hecho
    }

    fn boton(&self, ui: &Ui, caja: Rect, m: &Mando, clave: Option<Id>) -> Option<Accion> {
        let id = clave?.with(m.nombre);
        let q = pulsable(ui, caja, id, m.activa);
        let o = if !m.activa { 0.4 } else if q.is_pointer_button_down_on() { 0.7 } else { 1.0 };
        let puesto = m.principal && m.activa;
        let fondo = if puesto { acento() } else if q.hovered() { gris(0.23) } else { PANTALLA_ACTIVA };
        let tinta = con_opacidad(if puesto { SOBRE_ACENTO } else { LUZ }, o);
        barra(ui.painter(), caja, caja.height() / 2.0, con_opacidad(fondo, o));
        match m.rotulo {
            Rotulo::Icono(i) => icono(ui.painter(), i, caja.center(), lado_de(i) * self.e, 1.7 * self.e, tinta),
            Rotulo::Texto(s) => {
                ui.painter().text(caja.center(), Align2::CENTER_CENTER, s, letra::media(11.0 * self.e), tinta);
            }
        }
        rotular(&q, Role::Button, m.activa, m.nombre);
        q.clicked().then_some(m.accion)
    }

    fn consola(&self, ui: &Ui, r: Rect, voz: Voz, clave: Option<Id>) -> Option<Accion> {
        let e = self.e;
        let p = ui.painter();
        p.add(Shape::convex_polygon(super::dibujo::contorno(r, 12.0 * e, 8), CARCASA, Stroke::NONE));
        let trazo = |radio: f32, zona: Rect, grosor: f32, color| {
            p.add(Shape::closed_line(super::dibujo::contorno(zona, radio, 8), Stroke::new(grosor, color)));
        };
        trazo(11.5 * e, r.shrink(0.5 * e), e, Color32::from_white_alpha(204));
        trazo(12.0 * e, r, 0.5, Color32::from_black_alpha(89));
        let teclas_w = self.mandos_ancho(ui);
        let teclas = Rect::from_min_max(pos2(r.right() - 4.0 * e - teclas_w, r.top() + 4.0 * e), r.max - Vec2::splat(4.0 * e));
        let lcd = Rect::from_min_max(r.min + Vec2::splat(4.0 * e), pos2(teclas.left() - 4.0 * e, r.bottom() - 4.0 * e));
        p.rect_filled(lcd, 0.0, PANTALLA);
        if e == 1.0 {
            trama(p, lcd);
        }
        let ave = Rect::from_min_size(pos2(lcd.right() - 36.0 * e, lcd.top()), vec2(33.0, 32.0) * e);
        self.ave(ui, ave, e, voz, lcd);
        tapar_esquinas(p, lcd, 8.0 * e, CARCASA);
        trazo(7.5 * e, lcd.shrink(0.5 * e), e, Color32::BLACK);
        let zona = Rect::from_min_max(pos2(lcd.left() + 9.0 * e, lcd.top()), pos2(ave.left() - 6.0 * e, lcd.bottom()));
        self.cuerpo(ui, zona, voz);

        p.add(Shape::convex_polygon(super::dibujo::contorno(teclas, 7.0 * e, 6), JUNTA, Stroke::NONE));
        let mut x = teclas.left() + e;
        let mut hecho = None;
        let n = self.mandos.len();
        for (k, m) in self.mandos.iter().enumerate() {
            let ancho = self.mando_ancho(ui, m);
            let caja = Rect::from_min_max(pos2(x, teclas.top() + e), pos2(x + ancho, teclas.bottom() - e));
            x += ancho + e;
            let radio = (6.0 * e).round() as u8;
            let (a, b) = (if k == 0 { radio } else { 0 }, if k + 1 == n { radio } else { 0 });
            let radios = CornerRadius { nw: a, sw: a, ne: b, se: b };
            let puesto = m.accion == Accion::Terminar && m.activa;
            let fondo = if puesto { acento() } else { TECLA };
            let tinta = if puesto { SOBRE_ACENTO } else { con_opacidad(SERIGRAFIA, if m.activa { 1.0 } else { 0.35 }) };
            if let Some(id) = clave {
                let q = tecla_fisica(ui, caja, id.with(m.nombre), false, m.activa, radios, fondo);
                rotular(&q, Role::Button, m.activa, m.nombre);
                if q.clicked() {
                    hecho = Some(m.accion);
                }
            } else {
                p.rect_filled(caja, radios, fondo);
            }
            match m.rotulo {
                Rotulo::Icono(i) => icono(p, i, caja.center(), lado_de(i) * e, 1.7 * e, tinta),
                Rotulo::Texto(s) => {
                    p.text(caja.center(), Align2::CENTER_CENTER, s, letra::media(11.0 * e), tinta);
                }
            }
        }
        hecho
    }

    fn ave(&self, ui: &Ui, caja: Rect, e: f32, voz: Voz, corte: Rect) {
        let canta = matches!(self.pulso, Pulso::Graba(_)) && !quieto() && !self.parada;
        let i = if canta { boca(&voz(3)) } else { 0 };
        if canta {
            animar(ui, 14.0 * self.ritmo);
        }
        let tam = vec2(36.5, 36.0) * e;
        let sitio = Rect::from_min_size(pos2(caja.center().x - tam.x / 2.0, caja.top() + if i == 2 { 2.5 } else { 3.5 } * e), tam);
        imagen(&ui.painter().with_clip_rect(corte.intersect(ui.clip_rect())), LCD[i], sitio, 0.0, Color32::WHITE);
    }

    fn cuerpo(&self, ui: &Ui, r: Rect, voz: Voz) {
        let e = self.e;
        let p = ui.painter();
        let c = r.center();
        match &self.cuerpo {
            Cuerpo::Trozos(v, aire) => {
                let mut x = r.left();
                for (n, tr) in v.iter().enumerate() {
                    let ancho = tr.ancho(e);
                    let sobra = if n + 1 == v.len() && matches!(tr, Trozo::Onda(..) | Trozo::Puntos(..)) { r.right() - x } else { ancho };
                    let z = Rect::from_min_size(pos2(x, r.top()), vec2(sobra, r.height()));
                    self.trozo(ui, tr, z, voz);
                    x += ancho + aire * e;
                }
            }
            Cuerpo::Circulo => {
                let ave = Rect::from_center_size(c + vec2(-1.0, 1.0) * e, vec2(33.0, 32.0) * 0.9 * e);
                self.ave(ui, ave, 0.9 * e, voz, r.expand(4.0));
                self.aro(ui, c, 21.0 * e, voz);
            }
            Cuerpo::Gorrion(negro) => {
                let canta = matches!(self.pulso, Pulso::Graba(_)) && !quieto() && !self.parada;
                let i = if canta { boca(&voz(3)) } else { 0 };
                let mut o = 1.0;
                if canta {
                    animar(ui, 14.0 * self.ritmo);
                } else if let Pulso::Trabaja(s) = self.pulso {
                    o = if quieto() { 0.7 } else { 0.8 + 0.2 * (s * 6.0).cos() as f32 };
                    if !quieto() {
                        animar(ui, 30.0 * self.ritmo);
                    }
                }
                let lado = 56.0 * e;
                let sitio = Rect::from_center_size(c, vec2(lado, lado * 360.0 / 365.0));
                imagen(p, LCD[i], sitio, 0.0, con_opacidad(if *negro { PANTALLA } else { Color32::WHITE }, o));
            }
            Cuerpo::Onda => self.onda_suelta(ui, Rect::from_center_size(c, vec2(132.0, 34.0) * e), voz),
        }
    }

    fn trozo(&self, ui: &Ui, tr: &Trozo, z: Rect, voz: Voz) {
        let e = self.e;
        let p = ui.painter();
        let c = z.left_center();
        match tr {
            Trozo::Texto(g, _) => {
                p.galley(pos2(z.left(), c.y - g.size().y / 2.0), g.clone(), LUZ);
            }
            Trozo::Onda(_, alto) => {
                if !self.parada {
                    animar(ui, 24.0 * self.ritmo);
                }
                onda(p, Rect::from_min_max(pos2(z.left(), c.y - alto * e / 2.0), pos2(z.right(), c.y + alto * e / 2.0)), voz, e);
            }
            Trozo::Puntos(_, s) => {
                let paso = 4.0 * e;
                let n = (z.width() / paso) as i64;
                let cabeza = (s * 16.0) as i64 % (n + 5);
                if !quieto() {
                    animar(ui, 16.0);
                }
                for i in 0..n {
                    let d = cabeza - i;
                    let o = if (0..5).contains(&d) { 1.0 - d as f32 * 0.17 } else { 0.22 };
                    p.circle_filled(c + vec2(i as f32 * paso + e, 0.0), e, con_opacidad(LUZ, o));
                }
            }
            Trozo::Punto(color) => {
                p.circle_filled(c + vec2(3.5 * e, 0.0), 3.5 * e, *color);
            }
            Trozo::Hecho => icono(p, Icono::Visto, c + vec2(5.0 * e, 0.0), 11.0 * e, 1.7 * e, acento()),
            Trozo::Linea(color) => barra(p, Rect::from_center_size(z.center(), vec2(z.width(), 2.0 * e)), e, *color),
        }
    }

    fn aro(&self, ui: &Ui, c: Pos2, radio: f32, voz: Voz) {
        let p = ui.painter();
        let trazo = |color| Stroke::new(1.5 * self.e, color);
        aro(p, c, radio, trazo(LINEA));
        match self.pulso {
            Pulso::Espera => {}
            Pulso::Listo => {
                aro(p, c, radio, trazo(acento()));
            }
            Pulso::Graba(_) => {
                let v = voz(6);
                let parte = 0.06 + 0.94 * (v.iter().sum::<f32>() / v.len().max(1) as f32 * 1.3).min(1.0);
                arco(p, c, radio, PI / 2.0 - parte * PI, PI / 2.0 + parte * PI, trazo(acento()));
                if !self.parada {
                    animar(ui, 24.0 * self.ritmo);
                }
            }
            Pulso::Trabaja(s) => {
                let giro = if quieto() { PI / 2.0 } else { PI / 2.0 + (s * 300.0).to_radians() as f32 };
                arco(p, c, radio, giro - 0.22 * PI, giro + 0.22 * PI, trazo(LUZ));
                if !quieto() {
                    animar(ui, 30.0 * self.ritmo);
                }
            }
        }
    }

    fn onda_suelta(&self, ui: &Ui, r: Rect, voz: Voz) {
        const N: usize = 22;
        let e = self.e;
        let alturas: Vec<f32> = match self.pulso {
            Pulso::Graba(_) => {
                let v = voz(N / 2);
                if !self.parada {
                    animar(ui, 24.0 * self.ritmo);
                }
                (0..N)
                    .map(|i| {
                        let d = if i < N / 2 { N / 2 - 1 - i } else { i - N / 2 };
                        v.len().checked_sub(1 + d).map_or(0.0, |j| v[j].min(1.0) * (1.0 - 0.6 * d as f32 / (N / 2) as f32))
                    })
                    .collect()
            }
            Pulso::Trabaja(s) if !quieto() => {
                animar(ui, 24.0);
                (0..N).map(|i| (s * 7.0 - i as f64 * 0.45).sin().max(0.0) as f32 * 0.3).collect()
            }
            _ => vec![0.0; N],
        };
        let paso = r.width() / N as f32;
        let caja = |i: usize, a: f32| {
            let h = (3.0 + a * 27.0) * e;
            Rect::from_center_size(pos2(r.left() + (i as f32 + 0.5) * paso, r.center().y), vec2(3.0 * e, h))
        };
        let p = ui.painter();
        for (i, a) in alturas.iter().enumerate() {
            barra(p, caja(i, *a).expand(1.25 * e), 2.75 * e, PANTALLA);
        }
        for (i, a) in alturas.iter().enumerate() {
            barra(p, caja(i, *a), 1.5 * e, acento());
        }
    }
}

const LCD: [&str; 3] = ["lcd-cerrado", "lcd-medio", "lcd-abierto"];

pub fn onda(p: &Painter, r: Rect, voz: Voz, e: f32) {
    let (paso, ancho) = (4.0 * e, 2.0 * e);
    let v = voz(((r.width() / paso) as usize).min(80));
    for (i, nivel) in v.iter().enumerate() {
        let h = (nivel.min(1.0) * r.height()).max(ancho);
        let x = r.right() - (v.len() - i) as f32 * paso;
        let c = con_opacidad(LUZ, 0.3 + 0.7 * i as f32 / v.len() as f32);
        barra(p, Rect::from_min_size(pos2(x, r.center().y - h / 2.0), vec2(ancho, h)), ancho / 2.0, c);
    }
}

pub fn voz_de_muestra(ahora: f64) -> impl Fn(usize) -> Vec<f32> {
    let s = if quieto() { 4.0 } else { ahora % 1000.0 };
    let nivel = |s: f64| {
        let frase = ((s * 1.9).sin() * 0.6 + 0.5).max(0.0);
        (frase * (0.25 + ((s * 9.3).sin() * (s * 5.1).cos()).abs() * 0.9)).min(1.0) as f32
    };
    move |n| (0..n).map(|i| nivel(s - (n - i) as f64 * 0.035)).collect()
}

pub fn hacer(m: &dyn Modelo, a: Accion) {
    match a {
        Accion::Cancelar => m.ordenar(Orden::Cancelar),
        Accion::Terminar => m.ordenar(Orden::Terminar),
        Accion::Recuperar(id) => m.ordenar(Orden::Retranscribir(id, None)),
        Accion::Ver(_) | Accion::Cerrar => {}
    }
}

pub fn sombra(p: &Painter, r: Rect) {
    for i in 0..10 {
        let k = i as f32;
        let zona = r.translate(vec2(0.0, 3.0)).expand(10.0 - k);
        let radio = zona.height() / 2.0;
        p.add(egui::epaint::RectShape::new(zona, radio.min(22.0), Color32::from_black_alpha(5), Stroke::NONE, StrokeKind::Inside));
    }
}
