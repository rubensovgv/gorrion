use super::{audio::com, teclado::abajo};
use crate::plataforma::PROPIA;
use gorrion_nucleo::{contrato::Unpasted, fallo::informe, plataforma::Entrega};
use std::{
    path::Path,
    sync::atomic::Ordering,
    thread::sleep,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND},
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::{
            Com::{CLSCTX_ALL, CoCreateInstance},
            DataExchange::{
                CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber,
                IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
            Threading::{
                GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
            },
        },
        UI::{
            Accessibility::{CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId},
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::{
                CreateWindowExW, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, HWND_MESSAGE,
                WINDOW_EX_STYLE, WINDOW_STYLE,
            },
        },
    },
    core::{HSTRING, PWSTR, w},
};

const TEXTO: u32 = 13;

pub struct Papel {
    duena: isize,
}

struct Abierto;

impl Abierto {
    fn abrir(duena: HWND) -> Option<Self> {
        let fin = Instant::now() + Duration::from_millis(600);
        while unsafe { OpenClipboard(Some(duena)) }.is_err() {
            if Instant::now() > fin {
                informe("portapapeles", &"ocupado");
                return None;
            }
            sleep(Duration::from_millis(12));
        }
        Some(Self)
    }
}

impl Drop for Abierto {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn leer(duena: HWND) -> Option<String> {
    let _a = Abierto::abrir(duena)?;
    unsafe {
        let h = HGLOBAL(GetClipboardData(TEXTO).ok()?.0);
        let p = GlobalLock(h) as *const u16;
        if p.is_null() {
            return None;
        }
        let largo = (0..1 << 24).take_while(|i| *p.add(*i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, largo));
        let _ = GlobalUnlock(h);
        Some(s)
    }
}

fn poner(duena: HWND, texto: &str) -> bool {
    let u: Vec<u16> = texto.encode_utf16().chain([0]).collect();
    let Some(_a) = Abierto::abrir(duena) else { return false };
    unsafe {
        let hecho = || -> windows::core::Result<()> {
            EmptyClipboard()?;
            let h = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2)?;
            let p = GlobalLock(h) as *mut u16;
            if p.is_null() {
                let e = windows::core::Error::from_thread();
                let _ = GlobalFree(Some(h));
                return Err(e);
            }
            p.copy_from_nonoverlapping(u.as_ptr(), u.len());
            let _ = GlobalUnlock(h);
            SetClipboardData(TEXTO, Some(HANDLE(h.0))).inspect_err(|_| drop(GlobalFree(Some(h))))?;
            Ok(())
        };
        hecho().is_ok()
    }
}

const TOPE: usize = 64 << 20;

/// CRÍTICO: todo lo que había en el portapapeles, con cada formato. Si algo no se puede guardar, no se toca.
/// Los que Windows rehace a partir de otro se saltan.
fn guardar(duena: HWND) -> Option<Vec<(u32, Vec<u8>)>> {
    let _a = Abierto::abrir(duena)?;
    let (mut todo, mut total, mut formato) = (Vec::new(), 0, 0);
    unsafe {
        loop {
            formato = EnumClipboardFormats(formato);
            if formato == 0 {
                return Some(todo);
            }
            match formato {
                2 if [8, 17].into_iter().any(|f| IsClipboardFormatAvailable(f).is_ok()) => continue,
                9 if IsClipboardFormatAvailable(8).is_ok() => continue,
                2 | 3 | 9 | 14 | 0x80..=0x8E | 0x200..=0x3FF => return None,
                _ => {}
            }
            let h = HGLOBAL(GetClipboardData(formato).ok()?.0);
            let largo = GlobalSize(h);
            total += largo;
            if total > TOPE {
                return None;
            }
            let p = GlobalLock(h) as *const u8;
            if p.is_null() {
                return None;
            }
            todo.push((formato, std::slice::from_raw_parts(p, largo).to_vec()));
            let _ = GlobalUnlock(h);
        }
    }
}

fn reponer(duena: HWND, todo: &[(u32, Vec<u8>)]) {
    let Some(_a) = Abierto::abrir(duena) else { return };
    unsafe {
        let _ = EmptyClipboard();
        for (formato, datos) in todo {
            let Ok(h) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, datos.len().max(1)) else { continue };
            let p = GlobalLock(h) as *mut u8;
            if !p.is_null() {
                p.copy_from_nonoverlapping(datos.as_ptr(), datos.len());
                let _ = GlobalUnlock(h);
            }
            if p.is_null() || SetClipboardData(*formato, Some(HANDLE(h.0))).is_err() {
                let _ = GlobalFree(Some(h));
            }
        }
    }
}

fn con_control(letra: VIRTUAL_KEY) -> bool {
    let toque = |vk: VIRTUAL_KEY, sube: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: unsafe { MapVirtualKeyW(vk.0.into(), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: if sube { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    };
    let serie =
        [toque(VK_CONTROL, false), toque(letra, false), toque(letra, true), toque(VK_CONTROL, true)];
    unsafe { SendInput(&serie, size_of::<INPUT>() as i32) == serie.len() as u32 }
}

fn delante() -> (HWND, u32) {
    unsafe {
        let w = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        (w, pid)
    }
}

fn elevado(proceso: HANDLE) -> Option<bool> {
    unsafe {
        let mut ficha = HANDLE::default();
        OpenProcessToken(proceso, TOKEN_QUERY, &mut ficha).ok()?;
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        let r = GetTokenInformation(
            ficha,
            TokenElevation,
            Some((&raw mut e).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut n,
        );
        let _ = CloseHandle(ficha);
        r.ok()?;
        Some(e.TokenIsElevated != 0)
    }
}

/// CRÍTICO: Windows descarta en silencio las teclas enviadas a una app de administrador. Hay que saberlo antes para decirlo.
fn de_administrador(pid: u32) -> bool {
    unsafe {
        if elevado(GetCurrentProcess()) == Some(true) {
            return false;
        }
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let r = elevado(p).unwrap_or(true);
        let _ = CloseHandle(p);
        r
    }
}

fn ruta(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}

fn descripcion(ruta: &str) -> Option<String> {
    let r = HSTRING::from(ruta);
    unsafe {
        let n = GetFileVersionInfoSizeW(&r, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&r, None, n, b.as_mut_ptr().cast()).ok()?;
        let (mut p, mut largo) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr().cast(), w!("\\VarFileInfo\\Translation"), &mut p, &mut largo).as_bool()
            || largo < 4
        {
            return None;
        }
        let l = std::slice::from_raw_parts(p as *const u16, 2);
        let campo = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", l[0], l[1]));
        if !VerQueryValueW(b.as_ptr().cast(), &campo, &mut p, &mut largo).as_bool() || largo < 2 {
            return None;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, largo as usize - 1));
        Some(s.trim_matches(['\0', ' ']).to_string()).filter(|s| !s.is_empty())
    }
}

impl Papel {
    pub fn abrir() -> Self {
        let w = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Gorrion"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        };
        Self { duena: w.map(|w| w.0 as isize).unwrap_or(0) }
    }

    fn duena(&self) -> HWND {
        HWND(self.duena as *mut _)
    }

    fn accesible() -> Option<String> {
        com();
        unsafe {
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).ok()?;
            let e = a.GetFocusedElement().ok()?;
            let p: IUIAutomationTextPattern = e.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
            let r = p.GetSelection().ok()?;
            if r.Length().ok()? == 0 {
                return None;
            }
            Some(r.GetElement(0).ok()?.GetText(4096).ok()?.to_string()).filter(|s| !s.trim().is_empty())
        }
    }

    /// CRÍTICO: pide la copia a la app y devuelve el portapapeles a como estaba. Nunca en un terminal: allí Ctrl+C corta el programa.
    fn copiando(&self) -> Option<String> {
        let (w, _) = delante();
        let mut b = [0u16; 128];
        let n = unsafe { GetClassNameW(w, &mut b) } as usize;
        let clase = String::from_utf16_lossy(&b[..n]);
        if ["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "mintty"].contains(&clase.as_str()) {
            return None;
        }
        let fin = Instant::now() + Duration::from_millis(1200);
        while [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].into_iter().any(abajo) {
            if Instant::now() > fin {
                return None;
            }
            sleep(Duration::from_millis(15));
        }
        let antes = guardar(self.duena())?;
        let turno = unsafe { GetClipboardSequenceNumber() };
        if !con_control(VK_C) {
            return None;
        }
        let fin = Instant::now() + Duration::from_millis(500);
        while unsafe { GetClipboardSequenceNumber() } == turno {
            if Instant::now() > fin {
                return None;
            }
            sleep(Duration::from_millis(15));
        }
        sleep(Duration::from_millis(30));
        let nuevo = leer(self.duena());
        reponer(self.duena(), &antes);
        nuevo.filter(|s| !s.trim().is_empty())
    }
}

impl Entrega for Papel {
    fn copiar(&self, texto: &str) -> bool {
        poner(self.duena(), texto)
    }

    fn pegar(&self) -> Result<(), Unpasted> {
        if PROPIA.load(Ordering::Relaxed) {
            return Err(Unpasted::Own);
        }
        let (w, pid) = delante();
        if w.is_invalid() || pid == 0 {
            return Err(Unpasted::Other);
        }
        if de_administrador(pid) {
            return Err(Unpasted::Elevated);
        }
        if con_control(VK_V) { Ok(()) } else { Err(Unpasted::Other) }
    }

    fn seleccion(&self) -> Option<String> {
        if PROPIA.load(Ordering::Relaxed) {
            return None;
        }
        Self::accesible().or_else(|| self.copiando())
    }

    fn app_activa(&self) -> Option<String> {
        let (_, pid) = delante();
        let r = ruta(pid)?;
        descripcion(&r).or_else(|| Some(Path::new(&r).file_stem()?.to_string_lossy().into_owned()))
    }
}
