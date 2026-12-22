use super::{Accion, Avisar, Icono, Linea, Peticion, hacer, menu};
use crate::orden::Modelo;
use std::{cell::RefCell, sync::Arc, sync::mpsc::channel, thread};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::*,
        System::{
            LibraryLoader::GetModuleHandleW,
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, w},
};

const AVISA: u32 = WM_APP + 1;
const PINTA: u32 = WM_APP + 2;
const FUERA: u32 = WM_APP + 3;
const CON_TECLADO: u32 = NIN_SELECT | 1;

struct Dentro {
    modelo: Arc<dyn Modelo>,
    avisar: Avisar,
    icono: Icono,
    puesto: Option<HICON>,
    vuelve: u32,
}

thread_local!(static DENTRO: RefCell<Option<Dentro>> = const { RefCell::new(None) });

fn barra_clara() -> bool {
    let mut v = 0u32;
    let mut n = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut v).cast()),
            Some(&mut n),
        )
    };
    r.is_ok() && v == 1
}

unsafe fn dibujar(icono: Icono) -> Option<HICON> {
    unsafe {
        let lado = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).max(16);
        let reposo = if barra_clara() { [20; 3] } else { [250; 3] };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: lado,
                biHeight: -lado,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut puntos = std::ptr::null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut puntos, None, 0).ok()?;
        let destino = std::slice::from_raw_parts_mut(puntos.cast::<u32>(), (lado * lado) as usize);
        for (d, [r, g, b, a]) in destino.iter_mut().zip(icono.puntos(lado as u32, reposo)) {
            *d = u32::from_be_bytes([a, r, g, b]);
        }
        let vacio = vec![0u8; (lado as usize).div_ceil(16) * 2 * lado as usize];
        let mascara = CreateBitmap(lado, lado, 1, 1, Some(vacio.as_ptr().cast()));
        let i = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: mascara, hbmColor: color, ..Default::default() });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mascara.into());
        i.ok()
    }
}

// CRÍTICO: `Shell_NotifyIconW` deja entrar otros mensajes mientras espera; con `DENTRO` prestado, la app se caería.
unsafe fn poner(v: HWND, nueva: bool) {
    unsafe {
        let Some(que) = DENTRO.with_borrow(|d| d.as_ref().map(|d| d.icono)) else { return };
        let icono = dibujar(que);
        let mut n = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: v,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: AVISA,
            hIcon: icono.unwrap_or_default(),
            ..Default::default()
        };
        for (a, b) in n.szTip.iter_mut().zip(que.rotulo().encode_utf16()) {
            *a = b;
        }
        if nueva || !Shell_NotifyIconW(NIM_MODIFY, &n).as_bool() {
            let _ = Shell_NotifyIconW(NIM_ADD, &n);
            n.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &n);
        }
        let viejo = DENTRO.with_borrow_mut(|d| d.as_mut().and_then(|d| std::mem::replace(&mut d.puesto, icono)));
        if let Some(viejo) = viejo {
            let _ = DestroyIcon(viejo);
        }
    }
}

unsafe fn colgar(lineas: Vec<Linea>, acciones: &mut Vec<Accion>) -> Option<HMENU> {
    unsafe {
        let m = CreatePopupMenu().ok()?;
        let limpio = |s: &str| s.replace('&', "&&").replace('\t', " ");
        for l in lineas {
            let _ = match l {
                Linea::Raya => AppendMenuW(m, MF_SEPARATOR, 0, None),
                Linea::Sub(texto, v) => {
                    let gris = if v.is_empty() { MF_GRAYED } else { MF_ENABLED };
                    let hijo = colgar(v, acciones)?;
                    AppendMenuW(m, MF_POPUP | gris, hijo.0 as usize, &HSTRING::from(limpio(&texto)))
                }
                Linea::Boton { texto, atajo, activo, marcado, accion } => {
                    acciones.push(accion);
                    let gris = if activo { MF_ENABLED } else { MF_GRAYED };
                    let punto = if marcado == Some(true) { MF_CHECKED } else { MF_UNCHECKED };
                    let atajo = if atajo.is_empty() { String::new() } else { format!("\t{atajo}") };
                    let texto = HSTRING::from(format!("{}{atajo}", limpio(&texto)));
                    AppendMenuW(m, MF_STRING | gris | punto, acciones.len(), &texto)
                }
            };
        }
        Some(m)
    }
}

unsafe fn desplegar(v: HWND) {
    unsafe {
        let Some((modelo, avisar)) = DENTRO.with_borrow(|d| d.as_ref().map(|d| (d.modelo.clone(), d.avisar.clone()))) else {
            return;
        };
        let mut acciones = Vec::new();
        let Some(m) = colgar(menu(&modelo.estado()), &mut acciones) else { return };
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let antes = GetForegroundWindow();
        let _ = SetForegroundWindow(v);
        let n = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0, p.x, p.y, v, None).0;
        let _ = PostMessageW(Some(v), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        let Some(a) = (n as usize).checked_sub(1).and_then(|i| acciones.get(i)).copied() else { return };
        if !matches!(a, Accion::Pide(_)) && !antes.is_invalid() {
            let _ = SetForegroundWindow(antes);
        }
        hacer(&*modelo, &avisar, a);
    }
}

fn pedir(p: Peticion) {
    if let Some(f) = DENTRO.with_borrow(|d| d.as_ref().map(|d| d.avisar.clone())) {
        f(p);
    }
}

unsafe extern "system" fn atender(v: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            AVISA => match (lp.0 & 0xFFFF) as u32 {
                NIN_SELECT | CON_TECLADO => pedir(Peticion::Abrir(None)),
                WM_CONTEXTMENU => desplegar(v),
                _ => {}
            },
            PINTA => {
                let color = (lp.0 as u32).to_be_bytes();
                DENTRO.with_borrow_mut(|d| {
                    if let Some(d) = d {
                        d.icono = Icono { graba: wp.0 == 1, color: [color[1], color[2], color[3]] };
                    }
                });
                poner(v, false);
            }
            WM_SETTINGCHANGE => poner(v, false),
            FUERA => {
                let n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: v, uID: 1, ..Default::default() };
                let _ = Shell_NotifyIconW(NIM_DELETE, &n);
                let _ = DestroyWindow(v);
                PostQuitMessage(0);
            }
            // CRÍTICO: al apagar el equipo Windows mata el proceso en cuanto se vuelve de aquí; antes hay que cerrar el audio.
            WM_ENDSESSION if wp.0 != 0 => pedir(Peticion::Fin),
            _ if DENTRO.with_borrow(|d| d.as_ref().is_some_and(|d| d.vuelve == m)) => poner(v, true),
            _ => return DefWindowProcW(v, m, wp, lp),
        }
        LRESULT(0)
    }
}

/// ARQUITECTURA: ventana propia y oculta en su hilo. El menú bloquea mientras está abierto y la interfaz no puede esperar.
pub struct Bandeja(isize);

impl Bandeja {
    pub fn abrir(modelo: Arc<dyn Modelo>, avisar: Avisar) -> Option<Self> {
        let (tx, rx) = channel();
        thread::Builder::new()
            .name("bandeja".into())
            .spawn(move || unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let vuelve = RegisterWindowMessageW(w!("TaskbarCreated"));
                let icono = Icono::de(&modelo.estado());
                DENTRO.with_borrow_mut(|d| *d = Some(Dentro { modelo, avisar, icono, puesto: None, vuelve }));
                let modulo = GetModuleHandleW(None).unwrap_or_default();
                let clase = WNDCLASSW {
                    lpfnWndProc: Some(atender),
                    hInstance: modulo.into(),
                    lpszClassName: w!("GorrionBandeja"),
                    ..Default::default()
                };
                RegisterClassW(&clase);
                let v = CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    w!("GorrionBandeja"),
                    w!("Gorrión"),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    Some(modulo.into()),
                    None,
                );
                let _ = tx.send(v.as_ref().map(|v| v.0 as isize).ok());
                let Ok(v) = v else { return };
                poner(v, true);
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            })
            .ok()?;
        rx.recv().ok()?.map(Self)
    }

    fn mandar(&self, m: u32, a: usize, b: isize) {
        let _ = unsafe { PostMessageW(Some(HWND(self.0 as *mut _)), m, WPARAM(a), LPARAM(b)) };
    }

    pub fn pintar(&self, i: Icono) {
        self.mandar(PINTA, usize::from(i.graba), u32::from_be_bytes([0, i.color[0], i.color[1], i.color[2]]) as isize);
    }

    pub fn cerrar(&self) {
        unsafe {
            SendMessageTimeoutW(HWND(self.0 as *mut _), FUERA, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None);
        }
    }
}
