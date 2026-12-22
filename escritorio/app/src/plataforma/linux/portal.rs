use crate::plataforma::teclas;
use gorrion_nucleo::{
    contrato::{Modifiers, PermissionState, Shortcut, ShortcutAction, Shortcuts, Unpasted},
    fallo::informe,
    idioma::t,
    plataforma::{Avisar, Pulsar},
};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::channel,
    },
    thread,
    time::{Duration, Instant},
};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value},
};

const NOMBRE: &str = "org.freedesktop.portal.Desktop";
const RUTA: &str = "/org/freedesktop/portal/desktop";
const ATAJOS: &str = "org.freedesktop.portal.GlobalShortcuts";
const REMOTO: &str = "org.freedesktop.portal.RemoteDesktop";
const MAYUS: i32 = 42;
const INSERTAR: i32 = 110;
pub const APP: &str = "app.gorrion.Gorrion";

type Opciones<'a> = HashMap<&'a str, Value<'a>>;
type Hojas = HashMap<String, OwnedValue>;

pub struct Portal {
    con: Connection,
    testigo: PathBuf,
    turno: AtomicU64,
    estado: Arc<Mutex<Atajos>>,
    pub atajos: u32,
    pub remoto: u32,
}

#[derive(Default)]
struct Atajos {
    sesion: Option<OwnedObjectPath>,
    vez: u64,
    pulsar: Option<Pulsar>,
    rotulos: BTreeMap<ShortcutAction, String>,
    pedidos: Option<Shortcuts>,
    avisar: Option<Avisar>,
    toque: Option<(Instant, bool)>,
}

fn id(a: ShortcutAction) -> &'static str {
    match a {
        ShortcutAction::Toggle => "dictar",
        ShortcutAction::Hold => "mantener",
        ShortcutAction::AddToDictionary => "diccionario",
        ShortcutAction::PasteLast => "pegar",
        ShortcutAction::Cancel => "cancelar",
    }
}

fn que(a: ShortcutAction) -> &'static str {
    match a {
        ShortcutAction::Toggle => t("Dictar", "Dictate"),
        ShortcutAction::Hold => t("Mantener para hablar", "Hold to talk"),
        ShortcutAction::AddToDictionary => t("Añadir al diccionario", "Add to dictionary"),
        ShortcutAction::PasteLast => t("Pegar el último", "Paste last"),
        ShortcutAction::Cancel => t("Cancelar", "Cancel"),
    }
}

fn disparo(a: &Shortcut) -> Option<String> {
    let m = a.modifiers;
    let mut s = String::new();
    for (si, nombre) in [(m.ctrl, "CTRL+"), (m.alt, "ALT+"), (m.shift, "SHIFT+"), (m.meta, "LOGO+")] {
        if si {
            s += nombre;
        }
    }
    Some(s + teclas::buscar(&a.code)?.nombre)
}

impl Portal {
    pub fn abrir(datos: &Path) -> Option<Arc<Self>> {
        let con = Connection::session().ok()?;
        let registro =
            Proxy::new(&con, NOMBRE, RUTA, "org.freedesktop.host.portal.Registry").ok()?;
        let _: zbus::Result<()> = registro.call("Register", &(APP, Opciones::new()));
        let version = |interfaz| {
            Proxy::new(&con, NOMBRE, RUTA, interfaz)
                .ok()
                .and_then(|p| p.get_property::<u32>("version").ok())
                .unwrap_or(0)
        };
        let (atajos, remoto) = (version(ATAJOS), version(REMOTO));
        Some(Arc::new(Self {
            con,
            testigo: datos.join("portal"),
            turno: AtomicU64::new(1),
            estado: Arc::default(),
            atajos,
            remoto,
        }))
    }

    fn nombre(&self) -> String {
        format!("gorrion{}_{}", std::process::id(), self.turno.fetch_add(1, Ordering::Relaxed))
    }

    fn esperar(
        &self, plazo: Duration, llamar: impl FnOnce(String) -> zbus::Result<OwnedObjectPath>,
    ) -> Option<Hojas> {
        self.responder(plazo, llamar).ok()
    }

    /// ARQUITECTURA: el error dice si alguien contestó que no. Un portal lento no es un no.
    fn responder(
        &self, plazo: Duration, llamar: impl FnOnce(String) -> zbus::Result<OwnedObjectPath>,
    ) -> Result<Hojas, bool> {
        let nombre = self.nombre();
        let yo = self.con.unique_name().ok_or(false)?.trim_start_matches(':').replace('.', "_");
        let ruta = format!("{RUTA}/request/{yo}/{nombre}");
        let p = Proxy::new(&self.con, NOMBRE, ruta, "org.freedesktop.portal.Request").map_err(|_| false)?;
        let mut respuestas = p.receive_signal("Response").map_err(|_| false)?;
        if let Err(e) = llamar(nombre) {
            informe("portal", &e);
            return Err(false);
        }
        let (tx, rx) = channel();
        thread::spawn(move || {
            let _ = tx.send(respuestas.next().and_then(|m| m.body().deserialize::<(u32, Hojas)>().ok()));
        });
        match rx.recv_timeout(plazo) {
            Ok(Some((0, h))) => Ok(h),
            Ok(Some((n, _))) => {
                informe("portal", &format!("respuesta {n}"));
                Err(true)
            }
            _ => {
                let _: zbus::Result<()> = p.call("Close", &());
                Err(false)
            }
        }
    }

    fn sesion(&self, interfaz: &'static str) -> Option<OwnedObjectPath> {
        let p = Proxy::new(&self.con, NOMBRE, RUTA, interfaz).ok()?;
        let h = self.esperar(Duration::from_secs(5), |n| {
            let o = Opciones::from([("session_handle_token", self.nombre().into()), ("handle_token", n.into())]);
            p.call("CreateSession", &(o,))
        })?;
        let ruta = String::try_from(h.get("session_handle")?.try_clone().ok()?).ok()?;
        ObjectPath::try_from(ruta).ok().map(Into::into)
    }

    fn cerrar(&self, sesion: &OwnedObjectPath) {
        if let Ok(p) = Proxy::new(&self.con, NOMBRE, sesion.as_ref(), "org.freedesktop.portal.Session") {
            let _: zbus::Result<()> = p.call("Close", &());
        }
    }

    pub fn escuchar(self: &Arc<Self>) {
        for (senal, abajo) in [("Activated", true), ("Deactivated", false)] {
            let yo = self.clone();
            thread::spawn(move || {
                let Ok(p) = Proxy::new(&yo.con, NOMBRE, RUTA, ATAJOS) else { return };
                let Ok(senales) = p.receive_signal(senal) else { return };
                for m in senales {
                    let cuerpo = m.body();
                    let Ok((sesion, atajo, _, _)) = cuerpo.deserialize::<(ObjectPath, String, u64, Hojas)>() else {
                        continue;
                    };
                    let pulsar = {
                        let mut e = yo.estado.lock().unwrap_or_else(|e| e.into_inner());
                        if e.sesion.as_ref().is_none_or(|s| s.as_str() != sesion.as_str()) {
                            continue;
                        }
                        e.toque = Some((Instant::now(), abajo));
                        e.pulsar.clone()
                    };
                    if let (Some(f), Some(a)) =
                        (pulsar, ShortcutAction::ALL.into_iter().find(|a| id(*a) == atajo))
                    {
                        f(a, abajo, Instant::now());
                    }
                }
            });
        }
        let yo = self.clone();
        thread::spawn(move || {
            let Ok(p) = Proxy::new(&yo.con, NOMBRE, RUTA, ATAJOS) else { return };
            let Ok(senales) = p.receive_signal("ShortcutsChanged") else { return };
            for m in senales {
                if let Ok((_, lista)) =
                    m.body().deserialize::<(ObjectPath, Vec<(String, Hojas)>)>()
                {
                    yo.rotular(&lista);
                }
            }
        });
    }

    fn rotular(&self, lista: &[(String, Hojas)]) {
        let mut e = self.estado.lock().unwrap_or_else(|e| e.into_inner());
        for (atajo, datos) in lista {
            let Some(a) = ShortcutAction::ALL.into_iter().find(|a| id(*a) == atajo) else { continue };
            let texto = datos.get("trigger_description").and_then(|v| v.downcast_ref::<String>().ok());
            e.rotulos.insert(a, texto.unwrap_or_default());
        }
        let avisar = e.avisar.clone();
        drop(e);
        if let Some(f) = avisar {
            f();
        }
    }

    pub fn al_rotular(&self, f: Avisar) {
        self.estado.lock().unwrap_or_else(|e| e.into_inner()).avisar = Some(f);
    }

    pub fn rotulos(&self) -> BTreeMap<ShortcutAction, String> {
        self.estado.lock().unwrap_or_else(|e| e.into_inner()).rotulos.clone()
    }

    /// ARQUITECTURA: el escritorio pregunta al usuario, así que se registra en otro hilo y solo si algo cambia.
    pub fn configurar(self: &Arc<Self>, atajos: &Shortcuts, cancelar: Option<Shortcut>, pulsar: Pulsar) {
        let mut todos = atajos.clone();
        if let Some(c) = cancelar {
            let inicial = c.code == "Escape" && c.modifiers == Modifiers { shift: true, ..Default::default() };
            todos.insert(
                ShortcutAction::Cancel,
                if inicial {
                    Shortcut {
                        code: "Backspace".into(),
                        modifiers: Modifiers { ctrl: true, shift: true, ..Default::default() },
                    }
                } else {
                    c
                },
            );
        }
        let (vieja, vez) = {
            let mut e = self.estado.lock().unwrap_or_else(|e| e.into_inner());
            e.pulsar = Some(pulsar);
            if e.pedidos.as_ref() == Some(&todos) {
                return;
            }
            e.pedidos = Some(todos.clone());
            e.vez += 1;
            (e.sesion.take(), e.vez)
        };
        let yo = self.clone();
        thread::spawn(move || {
            if let Some(s) = vieja {
                yo.cerrar(&s);
            }
            let Some(sesion) = yo.sesion(ATAJOS) else { return };
            {
                let mut e = yo.estado.lock().unwrap_or_else(|e| e.into_inner());
                if e.vez != vez {
                    drop(e);
                    return yo.cerrar(&sesion);
                }
                e.sesion = Some(sesion.clone());
            }
            let lista: Vec<(&str, Opciones)> = todos
                .iter()
                .filter_map(|(accion, a)| {
                    Some((
                        id(*accion),
                        Opciones::from([
                            ("description", que(*accion).into()),
                            ("preferred_trigger", disparo(a)?.into()),
                        ]),
                    ))
                })
                .collect();
            let Ok(p) = Proxy::new(&yo.con, NOMBRE, RUTA, ATAJOS) else { return };
            let r = yo.esperar(Duration::from_secs(600), |n| {
                p.call("BindShortcuts", &(&sesion, lista, "", Opciones::from([("handle_token", n.into())])))
            });
            let dados = r
                .and_then(|mut h| Vec::<(String, Hojas)>::try_from(h.remove("shortcuts")?).ok())
                .unwrap_or_default();
            yo.rotular(&dados);
        });
    }

    /// CRÍTICO: Wayland solo avisa de la tecla del atajo. Los modificadores se sueltan un instante después, y con
    /// ellos puestos el pegado sería otra combinación.
    pub fn teclas_pulsadas(&self) -> bool {
        match self.estado.lock().unwrap_or_else(|e| e.into_inner()).toque {
            Some((cuando, true)) => cuando.elapsed() < Duration::from_millis(2500),
            Some((cuando, false)) => cuando.elapsed() < Duration::from_millis(250),
            None => false,
        }
    }

    pub fn parar(&self) {
        self.estado.lock().unwrap_or_else(|e| e.into_inner()).pulsar = None;
    }

    pub fn abrir_ajustes(&self) -> bool {
        let Some(s) = self.estado.lock().unwrap_or_else(|e| e.into_inner()).sesion.clone() else { return false };
        self.atajos >= 2
            && Proxy::new(&self.con, NOMBRE, RUTA, ATAJOS)
                .and_then(|p| p.call::<_, _, ()>("ConfigureShortcuts", &(&s, "", Opciones::new())))
                .is_ok()
    }

    pub fn permiso(&self) -> PermissionState {
        if self.testigo.exists() { PermissionState::Granted } else { PermissionState::NotDetermined }
    }

    fn teclear(&self, primera: bool) -> Option<()> {
        let testigo = std::fs::read_to_string(&self.testigo).ok().filter(|t| !t.is_empty());
        if testigo.is_none() && !primera {
            return None;
        }
        let sesion = self.sesion(REMOTO)?;
        let r = (|| {
            let p = Proxy::new(&self.con, NOMBRE, RUTA, REMOTO).ok()?;
            self.esperar(Duration::from_secs(5), |n| {
                let mut o = Opciones::from([
                    ("handle_token", n.into()),
                    ("types", 1u32.into()),
                    ("persist_mode", 2u32.into()),
                ]);
                if let Some(v) = &testigo {
                    o.insert("restore_token", v.as_str().into());
                }
                p.call("SelectDevices", &(&sesion, o))
            })?;
            let plazo = if primera { 300 } else { 3 };
            let r = self.responder(Duration::from_secs(plazo), |n| {
                p.call("Start", &(&sesion, "", Opciones::from([("handle_token", n.into())])))
            });
            let h = match r {
                Ok(h) => h,
                Err(negado) => {
                    if negado {
                        let _ = std::fs::remove_file(&self.testigo);
                    }
                    return None;
                }
            };
            if let Some(nuevo) = h.get("restore_token").and_then(|v| v.downcast_ref::<String>().ok()) {
                let _ = std::fs::write(&self.testigo, nuevo);
            }
            if primera {
                return Some(());
            }
            let toca = |tecla: i32, estado: u32| {
                p.call::<_, _, ()>("NotifyKeyboardKeycode", &(&sesion, Opciones::new(), tecla, estado)).ok()
            };
            // CRÍTICO: el portal atiende cada llamada en un hilo, así que hay que esperar a cada una para que no
            // se desordenen. Si va lento, una tecla mantenida se repite y pega varias veces: Insertar solo se
            // pulsa cuando acaba de contestar rápido, y se suelta aunque algo falle.
            for i in 0..12 {
                let antes = Instant::now();
                toca(MAYUS, 1)?;
                if antes.elapsed() < Duration::from_millis(80) || i == 11 {
                    break;
                }
                toca(MAYUS, 0)?;
                thread::sleep(Duration::from_millis(120));
            }
            let pulsada = toca(INSERTAR, 1);
            let suelta = toca(INSERTAR, 0).or_else(|| toca(INSERTAR, 0));
            toca(MAYUS, 0).or_else(|| toca(MAYUS, 0));
            pulsada.and(suelta)?;
            thread::sleep(Duration::from_millis(40));
            Some(())
        })();
        self.cerrar(&sesion);
        r
    }

    pub fn pedir_permiso(&self) {
        let _ = self.teclear(true);
    }

    pub fn pegar(&self) -> Result<(), Unpasted> {
        self.teclear(false).ok_or(Unpasted::Permission)
    }
}
