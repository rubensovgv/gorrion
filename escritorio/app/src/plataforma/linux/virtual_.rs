use gorrion_nucleo::contrato::Unpasted;
use std::{
    io::Write,
    os::fd::AsFd,
    sync::Mutex,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_seat::WlSeat},
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1, zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

struct Nada;

impl Dispatch<WlRegistry, GlobalListContents> for Nada {
    fn event(
        _: &mut Self, _: &WlRegistry, _: <WlRegistry as wayland_client::Proxy>::Event, _: &GlobalListContents,
        _: &Connection, _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(Nada: ignore WlSeat);
delegate_noop!(Nada: ZwpVirtualKeyboardManagerV1);
delegate_noop!(Nada: ZwpVirtualKeyboardV1);

const MAPA: &str = r#"xkb_keymap {
xkb_keycodes "g" { minimum = 8; maximum = 255; <LFSH> = 50; <INS> = 118; };
xkb_types "g" { type "ONE_LEVEL" { modifiers = none; level_name[Level1] = "Any"; }; };
xkb_compatibility "g" { interpret Any + AnyOf(all) { action = SetMods(modifiers=modMapMods,clearLocks); }; };
xkb_symbols "g" { key <LFSH> { type = "ONE_LEVEL", [ Shift_L ] }; key <INS> { type = "ONE_LEVEL", [ Insert ] }; modifier_map Shift { <LFSH> }; };
};"#;

/// Teclado virtual de Sway, Hyprland y otros compositores wlroots.
pub struct Virtual(Mutex<(EventQueue<Nada>, ZwpVirtualKeyboardV1)>, Instant);

impl Virtual {
    pub fn abrir() -> Option<Self> {
        let con = Connection::connect_to_env().ok()?;
        let (globales, mut cola) = registry_queue_init::<Nada>(&con).ok()?;
        let qh = cola.handle();
        let gestor: ZwpVirtualKeyboardManagerV1 = globales.bind(&qh, 1..=1, ()).ok()?;
        let asiento: WlSeat = globales.bind(&qh, 1..=1, ()).ok()?;
        let teclado = gestor.create_virtual_keyboard(&asiento, &qh, ());
        let fd = unsafe {
            use std::os::fd::FromRawFd;
            let n = libc::memfd_create(c"gorrion".as_ptr(), libc::MFD_CLOEXEC);
            if n < 0 {
                return None;
            }
            std::fs::File::from_raw_fd(n)
        };
        (&fd).write_all(MAPA.as_bytes()).and_then(|()| (&fd).write_all(&[0])).ok()?;
        teclado.keymap(1, fd.as_fd(), MAPA.len() as u32 + 1);
        cola.roundtrip(&mut Nada).ok()?;
        Some(Self(Mutex::new((cola, teclado)), Instant::now()))
    }

    pub fn pegar(&self) -> Result<(), Unpasted> {
        let mut d = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let (cola, teclado) = &mut *d;
        for (tecla, estado, mods) in [(42, 1, 1), (110, 1, 1), (110, 0, 1), (42, 0, 0)] {
            teclado.key(self.1.elapsed().as_millis() as u32, tecla, estado);
            teclado.modifiers(mods, 0, 0, 0);
            cola.roundtrip(&mut Nada).map_err(|_| Unpasted::Other)?;
            std::thread::sleep(Duration::from_millis(4));
        }
        Ok(())
    }
}
