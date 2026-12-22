use crate::plataforma::{Pantalla, Tocar, Toque};
use std::{cell::RefCell, sync::mpsc::channel, thread};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
                SetThreadDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const FUERA: u32 = 0x02A3;

thread_local!(static AVISO: RefCell<Option<Tocar>> = const { RefCell::new(None) });

fn avisar(t: Toque) {
    AVISO.with_borrow(|a| {
        if let Some(f) = a {
            f(t);
        }
    });
}

unsafe extern "system" fn atender(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let mut p = POINT::default();
        if (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m) {
            let _ = GetCursorPos(&mut p);
        }
        match m {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: w,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut t);
                avisar(Toque::Mover(p.x, p.y));
            }
            WM_LBUTTONDOWN => {
                SetCapture(w);
                avisar(Toque::Pulsar(p.x, p.y));
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                avisar(Toque::Soltar(p.x, p.y));
            }
            FUERA => avisar(Toque::Salir),
            _ => return DefWindowProcW(w, m, wp, lp),
        }
        LRESULT(0)
    }
}

struct Lienzo {
    dc: HDC,
    mapa: HBITMAP,
    puntos: *mut u32,
    w: u32,
    h: u32,
}

/// ARQUITECTURA: `WS_EX_NOACTIVATE` y `MA_NOACTIVATE`: ni al aparecer ni al pulsarla recibe el foco.
pub struct Isla {
    ventana: HWND,
    lienzo: Option<Lienzo>,
    visible: bool,
}

impl Isla {
    pub fn abrir(tocar: Tocar) -> Option<Self> {
        let (tx, rx) = channel();
        thread::Builder::new()
            .name("isla".into())
            .spawn(move || unsafe {
                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                AVISO.with_borrow_mut(|a| *a = Some(tocar));
                let modulo = GetModuleHandleW(None).unwrap_or_default();
                let clase = WNDCLASSW {
                    lpfnWndProc: Some(atender),
                    hInstance: modulo.into(),
                    lpszClassName: w!("GorrionIsla"),
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    ..Default::default()
                };
                RegisterClassW(&clase);
                let w = CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    w!("GorrionIsla"),
                    w!("Gorrión"),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    Some(modulo.into()),
                    None,
                );
                let _ = tx.send(w.as_ref().map(|w| w.0 as isize).ok());
                if w.is_err() {
                    return;
                }
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                    DispatchMessageW(&m);
                }
            })
            .ok()?;
        Some(Self { ventana: HWND(rx.recv().ok()?? as *mut _), lienzo: None, visible: false })
    }

    pub fn pantalla(&self, activa: bool) -> Option<Pantalla> {
        unsafe {
            let m = if activa {
                MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY)
            } else {
                MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
            };
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(m, &mut i).as_bool() {
                return None;
            }
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let RECT { left, top, right, bottom } = i.rcWork;
            Some(Pantalla { x: left, y: top, w: right - left, h: bottom - top, escala: x as f32 / 96.0 })
        }
    }

    fn preparar(&mut self, w: u32, h: u32) -> Option<&Lienzo> {
        if self.lienzo.as_ref().is_none_or(|l| l.w != w || l.h != h) {
            self.tirar();
            unsafe {
                let dc = CreateCompatibleDC(None);
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w as i32,
                        biHeight: -(h as i32),
                        biPlanes: 1,
                        biBitCount: 32,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut puntos = std::ptr::null_mut();
                let mapa = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut puntos, None, 0).ok()?;
                SelectObject(dc, mapa.into());
                self.lienzo = Some(Lienzo { dc, mapa, puntos: puntos.cast(), w, h });
            }
        }
        self.lienzo.as_ref()
    }

    fn tirar(&mut self) {
        if let Some(l) = self.lienzo.take() {
            unsafe {
                let _ = DeleteDC(l.dc);
                let _ = DeleteObject(l.mapa.into());
            }
        }
    }

    /// `puntos` son ARGB premultiplicados.
    pub fn pintar(&mut self, x: i32, y: i32, w: u32, h: u32, puntos: &[u32]) {
        let ventana = self.ventana;
        let Some(l) = self.preparar(w, h) else { return };
        unsafe {
            l.puntos.copy_from_nonoverlapping(puntos.as_ptr(), (w * h) as usize);
            let mezcla = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                ventana,
                None,
                Some(&POINT { x, y }),
                Some(&SIZE { cx: w as i32, cy: h as i32 }),
                Some(l.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&mezcla),
                ULW_ALPHA,
            );
            if !self.visible {
                let quieta = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS;
                let _ = SetWindowPos(ventana, Some(HWND_TOPMOST), 0, 0, 0, 0, quieta);
                self.visible = true;
            }
        }
    }

    pub fn ocultar(&mut self) {
        if std::mem::take(&mut self.visible) {
            let _ = unsafe { ShowWindowAsync(self.ventana, SW_HIDE) };
        }
    }
}

impl Drop for Isla {
    fn drop(&mut self) {
        self.tirar();
    }
}
