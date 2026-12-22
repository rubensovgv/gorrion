use crate::plataforma::teclas;
use gorrion_nucleo::{
    contrato::{Modifiers, Shortcut, ShortcutAction, ShortcutProblem, Shortcuts},
    plataforma::{Pulsar, Teclado},
};
use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Instant,
};
use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::{
            GetMessageW, KillTimer, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetTimer, WM_APP, WM_HOTKEY,
            WM_TIMER,
        },
    },
};

enum Orden {
    Todos(Shortcuts, Pulsar, Sender<BTreeMap<ShortcutAction, ShortcutProblem>>),
    Cancelar(Option<Shortcut>, Sender<bool>),
    Parar(Sender<()>),
}

/// ARQUITECTURA: `RegisterHotKey` y no un gancho de teclado: no retrasa las teclas, funciona sobre apps de administrador y Windows no lo retira en silencio.
pub struct Teclas {
    hilo: u32,
    ordenes: Mutex<Sender<Orden>>,
}

const CANCELAR: i32 = 100;

fn tecla(a: &Shortcut) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let t = teclas::buscar(&a.code)?;
    let vk = match t.codigo {
        "Pause" => VK_PAUSE.0 as u32,
        _ => unsafe { MapVirtualKeyW(t.barrido.into(), MAPVK_VSC_TO_VK_EX) },
    };
    let Modifiers { ctrl, alt, shift, meta } = a.modifiers;
    let mut m = MOD_NOREPEAT;
    for (si, k) in [(ctrl, MOD_CONTROL), (alt, MOD_ALT), (shift, MOD_SHIFT), (meta, MOD_WIN)] {
        if si {
            m |= k;
        }
    }
    (vk != 0).then_some((m, vk))
}

pub fn abajo(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0.into()) < 0 }
}

#[derive(Default)]
struct Mesa {
    puestos: BTreeMap<i32, (ShortcutAction, u32)>,
    pulsar: Option<Pulsar>,
    pulsada: Option<(ShortcutAction, u32)>,
}

impl Mesa {
    fn registrar(&mut self, id: i32, accion: ShortcutAction, a: &Shortcut) -> Option<ShortcutProblem> {
        let Some((m, vk)) = tecla(a) else { return Some(ShortcutProblem::Unsupported) };
        match unsafe { RegisterHotKey(None, id, m, vk) } {
            Ok(()) => {
                self.puestos.insert(id, (accion, vk));
                None
            }
            Err(_) if a.modifiers.meta => Some(ShortcutProblem::UsedBySystem),
            Err(_) => Some(ShortcutProblem::UsedByOtherApp),
        }
    }

    fn quitar(&mut self, id: i32) {
        if self.puestos.remove(&id).is_some() {
            let _ = unsafe { UnregisterHotKey(None, id) };
        }
    }

    fn vaciar(&mut self) {
        for id in self.puestos.keys().copied().collect::<Vec<_>>() {
            self.quitar(id);
        }
    }

    fn avisar(&self, accion: ShortcutAction, abajo: bool) {
        if let Some(f) = &self.pulsar {
            f(accion, abajo, Instant::now());
        }
    }

    fn mirar_suelta(&mut self) {
        if let Some((accion, vk)) = self.pulsada
            && unsafe { GetAsyncKeyState(vk as i32) } >= 0
        {
            self.pulsada = None;
            self.avisar(accion, false);
        }
    }

    fn atender(&mut self, o: Orden) {
        match o {
            Orden::Todos(atajos, pulsar, tx) => {
                self.vaciar();
                self.pulsar = Some(pulsar);
                let problemas = atajos
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (accion, a))| Some((*accion, self.registrar(i as i32 + 1, *accion, a)?)))
                    .collect();
                let _ = tx.send(problemas);
            }
            Orden::Cancelar(a, tx) => {
                self.quitar(CANCELAR);
                let bien = a.is_none_or(|a| self.registrar(CANCELAR, ShortcutAction::Cancel, &a).is_none());
                let _ = tx.send(bien);
            }
            Orden::Parar(tx) => {
                self.vaciar();
                self.pulsar = None;
                self.pulsada = None;
                let _ = tx.send(());
            }
        }
    }
}

fn vivir(rx: &Receiver<Orden>, listo: &Sender<u32>) {
    let mut m = MSG::default();
    let mut mesa = Mesa::default();
    unsafe {
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        let _ = listo.send(GetCurrentThreadId());
        let mut reloj = 0;
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            match m.message {
                WM_APP => {
                    while let Ok(o) = rx.try_recv() {
                        mesa.atender(o);
                    }
                }
                WM_HOTKEY => {
                    if let Some(p) = mesa.puestos.get(&(m.wParam.0 as i32)).copied() {
                        if let Some((antes, _)) = mesa.pulsada.replace(p) {
                            mesa.avisar(antes, false);
                        }
                        mesa.avisar(p.0, true);
                        if reloj == 0 {
                            reloj = SetTimer(None, 0, 15, None);
                        }
                    }
                }
                WM_TIMER => {
                    mesa.mirar_suelta();
                    if mesa.pulsada.is_none() && reloj != 0 {
                        let _ = KillTimer(None, reloj);
                        reloj = 0;
                    }
                }
                _ => {}
            }
        }
    }
}

impl Teclas {
    pub fn abrir() -> Self {
        let (tx, rx) = channel();
        let (listo, hilo) = channel();
        let _ = thread::Builder::new().name("atajos".into()).spawn(move || vivir(&rx, &listo));
        Self { hilo: hilo.recv().unwrap_or(0), ordenes: Mutex::new(tx) }
    }

    fn mandar<T>(&self, orden: impl FnOnce(Sender<T>) -> Orden) -> Option<T> {
        let (tx, rx) = channel();
        self.ordenes.lock().unwrap_or_else(|e| e.into_inner()).send(orden(tx)).ok()?;
        unsafe { PostThreadMessageW(self.hilo, WM_APP, WPARAM(0), LPARAM(0)).ok()? };
        rx.recv_timeout(std::time::Duration::from_secs(2)).ok()
    }
}

impl Teclado for Teclas {
    fn configurar(&self, atajos: &Shortcuts, pulsar: Pulsar) -> BTreeMap<ShortcutAction, ShortcutProblem> {
        self.mandar(|tx| Orden::Todos(atajos.clone(), pulsar, tx)).unwrap_or_default()
    }

    fn cancelar(&self, atajo: Option<&Shortcut>) -> bool {
        self.mandar(|tx| Orden::Cancelar(atajo.cloned(), tx)).unwrap_or(false)
    }

    fn parar(&self) {
        self.mandar(Orden::Parar);
    }

    fn teclas_pulsadas(&self) -> bool {
        [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].into_iter().any(abajo)
    }
}
