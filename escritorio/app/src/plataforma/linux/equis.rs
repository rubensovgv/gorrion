use crate::plataforma::teclas;
use gorrion_nucleo::{
    contrato::{Modifiers, Shortcut, ShortcutAction, ShortcutProblem, Shortcuts, Unpasted},
    plataforma::Pulsar,
};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        mpsc::{Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};
use x11rb::{
    connection::{Connection, RequestConnection},
    protocol::{
        Event,
        xkb::{self, ConnectionExt as _},
        xproto::*,
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

x11rb::atom_manager! {
    Atomos: AtomosCookie {
        CLIPBOARD,
        TARGETS,
        TIMESTAMP,
        UTF8_STRING,
        TEXTO: b"text/plain;charset=utf-8",
        GORRION_SELECCION,
        _NET_ACTIVE_WINDOW,
        _NET_WM_PID,
        _NET_WM_NAME,
    }
}

type Agarre = (u8, u16, ShortcutAction);

#[derive(Default)]
struct Dentro {
    agarres: Vec<Agarre>,
    cancelar: Option<Agarre>,
    pulsar: Option<Pulsar>,
    abajo: Vec<Agarre>,
    texto: Option<String>,
    espera: Option<Sender<Option<String>>>,
}

pub struct Equis {
    con: Arc<RustConnection>,
    raiz: Window,
    propia: Window,
    atomos: Atomos,
    dentro: Arc<Mutex<Dentro>>,
}

const CERROJOS: [u16; 4] = [0, 2, 16, 18];
const UTILES: u16 = 1 | 4 | 8 | 64;

fn mascara(m: Modifiers) -> u16 {
    m.shift as u16 | (m.ctrl as u16) << 2 | (m.alt as u16) << 3 | (m.meta as u16) << 6
}

fn cerrar<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Equis {
    pub fn abrir() -> Option<Arc<Self>> {
        let (con, pantalla) = x11rb::connect(None).ok()?;
        let con = Arc::new(con);
        let raiz = con.setup().roots.get(pantalla)?.root;
        let propia = con.generate_id().ok()?;
        con.create_window(
            0,
            propia,
            raiz,
            -10,
            -10,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &CreateWindowAux::new().override_redirect(1).event_mask(EventMask::PROPERTY_CHANGE),
        )
        .ok()?;
        let atomos = Atomos::new(&*con).ok()?.reply().ok()?;
        if con.xkb_use_extension(1, 0).ok().and_then(|c| c.reply().ok()).is_some_and(|r| r.supported) {
            let solo = xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT;
            let _ = con
                .xkb_per_client_flags(
                    xkb::ID::USE_CORE_KBD.into(),
                    solo,
                    solo,
                    xkb::BoolCtrl::from(0u16),
                    xkb::BoolCtrl::from(0u16),
                    xkb::BoolCtrl::from(0u16),
                )
                .ok()
                .and_then(|c| c.reply().ok());
        }
        con.flush().ok()?;
        let yo = Arc::new(Self { con, raiz, propia, atomos, dentro: Arc::default() });
        let oye = yo.clone();
        thread::Builder::new().name("x11".into()).spawn(move || oye.escuchar()).ok()?;
        Some(yo)
    }

    fn escuchar(&self) {
        while let Ok(e) = self.con.wait_for_event() {
            match e {
                Event::KeyPress(k) => self.tecla(&k, true),
                Event::KeyRelease(k) => self.tecla(&k, false),
                Event::SelectionRequest(r) => {
                    let _ = self.servir(&r);
                }
                Event::SelectionNotify(n) => {
                    let texto = (n.property != x11rb::NONE)
                        .then(|| {
                            self.con
                                .get_property(true, self.propia, n.property, AtomEnum::ANY, 0, 1 << 20)
                                .ok()?
                                .reply()
                                .ok()
                        })
                        .flatten()
                        .and_then(|r| String::from_utf8(r.value).ok());
                    if let Some(tx) = cerrar(&self.dentro).espera.take() {
                        let _ = tx.send(texto);
                    }
                }
                _ => {}
            }
        }
    }

    fn tecla(&self, k: &KeyPressEvent, abajo: bool) {
        let ahora = Instant::now();
        let (accion, pulsar) = {
            let mut d = cerrar(&self.dentro);
            let accion = if abajo {
                let estado = u16::from(k.state) & UTILES;
                let Some(a) = d
                    .agarres
                    .iter()
                    .chain(&d.cancelar)
                    .find(|a| a.0 == k.detail && a.1 == estado)
                    .copied()
                else {
                    return;
                };
                if d.abajo.iter().any(|b| b.0 == a.0) {
                    return;
                }
                d.abajo.push(a);
                a.2
            } else {
                let Some(i) = d.abajo.iter().position(|b| b.0 == k.detail) else { return };
                d.abajo.remove(i).2
            };
            (accion, d.pulsar.clone())
        };
        if let Some(f) = pulsar {
            f(accion, abajo, ahora);
        }
    }

    fn servir(&self, r: &SelectionRequestEvent) -> Option<()> {
        let texto = cerrar(&self.dentro).texto.clone()?;
        let a = &self.atomos;
        let propiedad = if r.property == x11rb::NONE { r.target } else { r.property };
        let bien = if r.target == a.TARGETS {
            let lista = [a.TARGETS, a.TIMESTAMP, a.UTF8_STRING, a.TEXTO, AtomEnum::STRING.into()];
            self.con.change_property32(PropMode::REPLACE, r.requestor, propiedad, AtomEnum::ATOM, &lista)
        } else if r.target == a.TIMESTAMP {
            self.con.change_property32(PropMode::REPLACE, r.requestor, propiedad, AtomEnum::INTEGER, &[r.time])
        } else if r.target == a.UTF8_STRING || r.target == a.TEXTO {
            self.con.change_property8(PropMode::REPLACE, r.requestor, propiedad, r.target, texto.as_bytes())
        } else if r.target == u32::from(AtomEnum::STRING) {
            let latin: Vec<u8> =
                texto.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect();
            self.con.change_property8(PropMode::REPLACE, r.requestor, propiedad, r.target, &latin)
        } else {
            return self.contestar(r, x11rb::NONE);
        }
        .is_ok_and(|c| c.check().is_ok());
        self.contestar(r, if bien { propiedad } else { x11rb::NONE })
    }

    fn contestar(&self, r: &SelectionRequestEvent, property: Atom) -> Option<()> {
        let aviso = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: r.time,
            requestor: r.requestor,
            selection: r.selection,
            target: r.target,
            property,
        };
        self.con.send_event(false, r.requestor, EventMask::NO_EVENT, aviso).ok()?;
        self.con.flush().ok()
    }

    fn agarrar(&self, codigo: u8, m: u16) -> bool {
        let pedidos: Vec<_> = CERROJOS
            .iter()
            .filter_map(|c| {
                self.con
                    .grab_key(false, self.raiz, (m | c).into(), codigo, GrabMode::ASYNC, GrabMode::ASYNC)
                    .ok()
            })
            .collect();
        let bien = pedidos.len() == 4 && pedidos.into_iter().all(|p| p.check().is_ok());
        if !bien {
            self.soltar(codigo, m);
        }
        bien
    }

    fn soltar(&self, codigo: u8, m: u16) {
        for c in CERROJOS {
            let _ = self.con.ungrab_key(codigo, self.raiz, (m | c).into());
        }
        let _ = self.con.flush();
    }

    pub fn configurar(&self, atajos: &Shortcuts, pulsar: Pulsar) -> BTreeMap<ShortcutAction, ShortcutProblem> {
        self.parar();
        let mut problemas = BTreeMap::new();
        let mut agarres = Vec::new();
        for (accion, a) in atajos {
            let Some(t) = teclas::buscar(&a.code) else {
                problemas.insert(*accion, ShortcutProblem::Unsupported);
                continue;
            };
            let (codigo, m) = (t.evdev as u8 + 8, mascara(a.modifiers));
            if self.agarrar(codigo, m) {
                agarres.push((codigo, m, *accion));
            } else {
                problemas.insert(*accion, ShortcutProblem::UsedByOtherApp);
            }
        }
        let mut d = cerrar(&self.dentro);
        d.agarres = agarres;
        d.pulsar = Some(pulsar);
        problemas
    }

    pub fn cancelar(&self, atajo: Option<&Shortcut>) -> bool {
        let nuevo = atajo.and_then(|a| {
            Some((teclas::buscar(&a.code)?.evdev as u8 + 8, mascara(a.modifiers), ShortcutAction::Cancel))
        });
        let viejo = cerrar(&self.dentro).cancelar;
        if viejo == nuevo {
            return true;
        }
        if let Some(v) = viejo {
            self.soltar(v.0, v.1);
        }
        let bien = nuevo.is_none_or(|n| self.agarrar(n.0, n.1));
        cerrar(&self.dentro).cancelar = nuevo.filter(|_| bien);
        bien
    }

    pub fn parar(&self) {
        let viejos: Vec<Agarre> = {
            let mut d = cerrar(&self.dentro);
            d.abajo.clear();
            d.pulsar = None;
            let c = d.cancelar.take();
            d.agarres.drain(..).chain(c).collect()
        };
        for (codigo, m, _) in viejos {
            self.soltar(codigo, m);
        }
    }

    // CRÍTICO: mientras la tecla del atajo sigue abajo, X11 nos da a nosotros todo el teclado y el pegado se perdería.
    fn atajo_abajo(&self) -> bool {
        let codigos: Vec<u8> = cerrar(&self.dentro).abajo.iter().map(|a| a.0).collect();
        let mapa = self.con.query_keymap().ok().and_then(|c| c.reply().ok());
        mapa.is_some_and(|m| codigos.iter().any(|c| m.keys[usize::from(c / 8)] >> (c % 8) & 1 == 1))
    }

    pub fn teclas_pulsadas(&self) -> bool {
        if self.atajo_abajo() {
            return true;
        }
        self.con
            .query_pointer(self.raiz)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|r| u16::from(r.mask) & UTILES != 0)
    }

    pub fn copiar(&self, texto: &str) -> bool {
        cerrar(&self.dentro).texto = Some(texto.into());
        let hecho = || -> Option<bool> {
            for s in [self.atomos.CLIPBOARD, AtomEnum::PRIMARY.into()] {
                self.con.set_selection_owner(self.propia, s, x11rb::CURRENT_TIME).ok()?;
            }
            Some(self.con.get_selection_owner(self.atomos.CLIPBOARD).ok()?.reply().ok()?.owner == self.propia)
        };
        hecho().unwrap_or(false)
    }

    /// CRÍTICO: Mayús+Insertar pega en editores y también en terminales, donde Ctrl+V significa otra cosa.
    pub fn pegar(&self) -> Result<(), Unpasted> {
        let hecho = || -> Option<()> {
            let (mayus, insertar) = (42 + 8, 110 + 8);
            for (tipo, codigo) in [
                (KEY_PRESS_EVENT, mayus),
                (KEY_PRESS_EVENT, insertar),
                (KEY_RELEASE_EVENT, insertar),
                (KEY_RELEASE_EVENT, mayus),
            ] {
                self.con.xtest_fake_input(tipo, codigo, 0, self.raiz, 0, 0, 0).ok()?.check().ok()?;
            }
            self.con.flush().ok()
        };
        hecho().ok_or(Unpasted::Other)
    }

    pub fn seleccion(&self) -> Option<String> {
        let duena = self.con.get_selection_owner(AtomEnum::PRIMARY.into()).ok()?.reply().ok()?.owner;
        if duena == x11rb::NONE || duena == self.propia {
            return None;
        }
        let (tx, rx) = channel();
        cerrar(&self.dentro).espera = Some(tx);
        self.con
            .convert_selection(
                self.propia,
                AtomEnum::PRIMARY.into(),
                self.atomos.UTF8_STRING,
                self.atomos.GORRION_SELECCION,
                x11rb::CURRENT_TIME,
            )
            .ok()?;
        self.con.flush().ok()?;
        rx.recv_timeout(Duration::from_millis(600)).ok().flatten().filter(|s| !s.trim().is_empty())
    }

    pub fn activa(&self) -> Option<Window> {
        self.con
            .get_property(false, self.raiz, self.atomos._NET_ACTIVE_WINDOW, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?
            .value32()?
            .next()
            .filter(|w| *w != 0)
    }

    pub fn app_activa(&self) -> Option<String> {
        let w = self.activa()?;
        let r = self.con.get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256).ok()?.reply().ok()?;
        let clase = r.value.split(|b| *b == 0).filter(|p| !p.is_empty()).nth(1)?;
        let texto = String::from_utf8_lossy(clase);
        let nombre = texto.rsplit('.').next().unwrap_or(&texto);
        let mut letras = nombre.chars();
        Some(letras.next()?.to_uppercase().chain(letras).collect())
    }

    pub fn con_extension(&self, nombre: &'static str) -> bool {
        self.con.extension_information(nombre).ok().flatten().is_some()
    }
}
