use gorrion_nucleo::contrato::Modifiers;
use std::sync::Mutex;
use winit::keyboard::{KeyCode, ModifiersState};

type Pulsada = (String, Modifiers);

static DENTRO: Mutex<(Modifiers, Vec<Pulsada>)> =
    Mutex::new((Modifiers { ctrl: false, alt: false, shift: false, meta: false }, Vec::new()));

fn abrir() -> std::sync::MutexGuard<'static, (Modifiers, Vec<Pulsada>)> {
    DENTRO.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn modificadores(m: ModifiersState) {
    abrir().0 = Modifiers { ctrl: m.control_key(), alt: m.alt_key(), shift: m.shift_key(), meta: m.super_key() };
}

/// ARQUITECTURA: egui no cuenta la tecla física ni la de Windows, así que lo que se pulsa al elegir un atajo llega por aquí.
pub fn pulsar(codigo: KeyCode) {
    let mut d = abrir();
    let mods = d.0;
    d.1.push((format!("{codigo:?}"), mods));
    let sobran = d.1.len().saturating_sub(8);
    d.1.drain(..sobran);
}

pub fn recoger() -> (Modifiers, Vec<Pulsada>) {
    let mut d = abrir();
    (d.0, std::mem::take(&mut d.1))
}

pub fn vaciar() {
    abrir().1.clear();
}

pub fn solo_control() -> bool {
    let m = abrir().0;
    m.ctrl && !m.alt && !m.shift && !m.meta
}
