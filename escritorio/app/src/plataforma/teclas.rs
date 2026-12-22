pub struct Tecla {
    pub codigo: &'static str,
    pub evdev: u16,
    pub barrido: u16,
    pub nombre: &'static str,
    pub rotulo: &'static str,
}

const fn t(
    codigo: &'static str, evdev: u16, barrido: u16, nombre: &'static str, rotulo: &'static str,
) -> Tecla {
    Tecla { codigo, evdev, barrido, nombre, rotulo }
}

/// ARQUITECTURA: posición física. `evdev` es de Linux, `barrido` de Windows y `nombre` el de xkb para los portales.
pub const TECLAS: &[Tecla] = &[
    t("Escape", 1, 1, "Escape", "Esc"),
    t("Digit1", 2, 2, "1", "1"),
    t("Digit2", 3, 3, "2", "2"),
    t("Digit3", 4, 4, "3", "3"),
    t("Digit4", 5, 5, "4", "4"),
    t("Digit5", 6, 6, "5", "5"),
    t("Digit6", 7, 7, "6", "6"),
    t("Digit7", 8, 8, "7", "7"),
    t("Digit8", 9, 9, "8", "8"),
    t("Digit9", 10, 10, "9", "9"),
    t("Digit0", 11, 11, "0", "0"),
    t("Minus", 12, 12, "minus", "-"),
    t("Equal", 13, 13, "equal", "="),
    t("Backspace", 14, 14, "BackSpace", "⌫"),
    t("Tab", 15, 15, "Tab", "Tab"),
    t("KeyQ", 16, 16, "q", "Q"),
    t("KeyW", 17, 17, "w", "W"),
    t("KeyE", 18, 18, "e", "E"),
    t("KeyR", 19, 19, "r", "R"),
    t("KeyT", 20, 20, "t", "T"),
    t("KeyY", 21, 21, "y", "Y"),
    t("KeyU", 22, 22, "u", "U"),
    t("KeyI", 23, 23, "i", "I"),
    t("KeyO", 24, 24, "o", "O"),
    t("KeyP", 25, 25, "p", "P"),
    t("BracketLeft", 26, 26, "bracketleft", "["),
    t("BracketRight", 27, 27, "bracketright", "]"),
    t("Enter", 28, 28, "Return", "↵"),
    t("KeyA", 30, 30, "a", "A"),
    t("KeyS", 31, 31, "s", "S"),
    t("KeyD", 32, 32, "d", "D"),
    t("KeyF", 33, 33, "f", "F"),
    t("KeyG", 34, 34, "g", "G"),
    t("KeyH", 35, 35, "h", "H"),
    t("KeyJ", 36, 36, "j", "J"),
    t("KeyK", 37, 37, "k", "K"),
    t("KeyL", 38, 38, "l", "L"),
    t("Semicolon", 39, 39, "semicolon", ";"),
    t("Quote", 40, 40, "apostrophe", "'"),
    t("Backquote", 41, 41, "grave", "`"),
    t("Backslash", 43, 43, "backslash", "\\"),
    t("KeyZ", 44, 44, "z", "Z"),
    t("KeyX", 45, 45, "x", "X"),
    t("KeyC", 46, 46, "c", "C"),
    t("KeyV", 47, 47, "v", "V"),
    t("KeyB", 48, 48, "b", "B"),
    t("KeyN", 49, 49, "n", "N"),
    t("KeyM", 50, 50, "m", "M"),
    t("Comma", 51, 51, "comma", ","),
    t("Period", 52, 52, "period", "."),
    t("Slash", 53, 53, "slash", "/"),
    t("Space", 57, 57, "space", ""),
    t("F1", 59, 59, "F1", "F1"),
    t("F2", 60, 60, "F2", "F2"),
    t("F3", 61, 61, "F3", "F3"),
    t("F4", 62, 62, "F4", "F4"),
    t("F5", 63, 63, "F5", "F5"),
    t("F6", 64, 64, "F6", "F6"),
    t("F7", 65, 65, "F7", "F7"),
    t("F8", 66, 66, "F8", "F8"),
    t("F9", 67, 67, "F9", "F9"),
    t("F10", 68, 68, "F10", "F10"),
    t("F11", 87, 87, "F11", "F11"),
    t("F12", 88, 88, "F12", "F12"),
    t("F13", 183, 0x64, "F13", "F13"),
    t("F14", 184, 0x65, "F14", "F14"),
    t("F15", 185, 0x66, "F15", "F15"),
    t("F16", 186, 0x67, "F16", "F16"),
    t("F17", 187, 0x68, "F17", "F17"),
    t("F18", 188, 0x69, "F18", "F18"),
    t("F19", 189, 0x6A, "F19", "F19"),
    t("F20", 190, 0x6B, "F20", "F20"),
    t("IntlBackslash", 86, 86, "less", "<"),
    t("Pause", 119, 0x45, "Pause", "Pausa"),
    t("ScrollLock", 70, 70, "Scroll_Lock", "Bloq"),
    t("Insert", 110, 0xE052, "Insert", "Ins"),
    t("Delete", 111, 0xE053, "Delete", "Supr"),
    t("Home", 102, 0xE047, "Home", "Inicio"),
    t("End", 107, 0xE04F, "End", "Fin"),
    t("PageUp", 104, 0xE049, "Prior", "RePág"),
    t("PageDown", 109, 0xE051, "Next", "AvPág"),
    t("ArrowUp", 103, 0xE048, "Up", "↑"),
    t("ArrowDown", 108, 0xE050, "Down", "↓"),
    t("ArrowLeft", 105, 0xE04B, "Left", "←"),
    t("ArrowRight", 106, 0xE04D, "Right", "→"),
];

pub fn buscar(codigo: &str) -> Option<&'static Tecla> {
    TECLAS.iter().find(|t| t.codigo == codigo)
}

pub fn rotulo(codigo: &str) -> Option<String> {
    let t = buscar(codigo)?;
    let propio = codigo.starts_with("Key") || codigo.starts_with("Digit") || !t.rotulo.chars().any(char::is_alphanumeric);
    let visto = if propio && !codigo.starts_with("Arrow") { dibujada(t) } else { None };
    Some(visto.unwrap_or_else(|| t.rotulo.to_string()))
}

#[cfg(windows)]
fn dibujada(t: &Tecla) -> Option<String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_CHAR, MAPVK_VSC_TO_VK_EX, MapVirtualKeyW};
    let c = unsafe {
        let vk = MapVirtualKeyW(u32::from(t.barrido), MAPVK_VSC_TO_VK_EX);
        MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR)
    };
    let letra = char::from_u32(c & 0x7FFF_FFFF)?;
    (!letra.is_control() && !letra.is_whitespace()).then(|| letra.to_uppercase().collect())
}

#[cfg(target_os = "linux")]
fn dibujada(t: &Tecla) -> Option<String> {
    use std::{collections::HashMap, sync::OnceLock};
    use x11rb::protocol::xproto::ConnectionExt;
    static MAPA: OnceLock<HashMap<u16, String>> = OnceLock::new();
    let leer = || -> Option<HashMap<u16, String>> {
        let (x, _) = x11rb::connect(None).ok()?;
        let r = x.get_keyboard_mapping(8, 128).ok()?.reply().ok()?;
        let n = usize::from(r.keysyms_per_keycode).max(1);
        let letra = |s: u32| match s {
            0x20..=0x7E | 0xA0..=0xFF => char::from_u32(s),
            0x0100_0100..=0x0110_FFFF => char::from_u32(s - 0x0100_0000),
            _ => None,
        };
        let una = |(i, k): (usize, &[u32])| {
            let c = letra(*k.first()?).filter(|c| !c.is_whitespace())?;
            Some((i as u16, c.to_uppercase().collect::<String>()))
        };
        Some(r.keysyms.chunks(n).enumerate().filter_map(una).collect())
    };
    MAPA.get_or_init(|| leer().unwrap_or_default()).get(&t.evdev).cloned()
}

#[cfg(target_os = "macos")]
fn dibujada(_: &Tecla) -> Option<String> {
    None
}
