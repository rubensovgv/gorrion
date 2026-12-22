use gorrion_nucleo::{
    contrato::{APIProvider, Capabilities},
    fallo::{Fallo, Res, informe},
    idioma::t,
    plataforma::{Llavero, Sesion},
};
use std::sync::Mutex;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
        },
        System::{
            Power::{PowerClearRequest, PowerCreateRequest, PowerRequestSystemRequired, PowerSetRequest},
            Registry::{
                HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
            },
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0},
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{HSTRING, PWSTR, w},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NO_ESTA: windows::core::HRESULT = windows::core::HRESULT(0x80070490u32 as i32);

pub fn leer_registro(clave: &str, valor: &str) -> Option<String> {
    let (clave, valor) = (HSTRING::from(clave), HSTRING::from(valor));
    let mut b = [0u16; 1024];
    let mut n = size_of_val(&b) as u32;
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, &clave, &valor, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n))
            .ok()
            .ok()?;
    }
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}

pub fn abrir_enlace(que: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(que), None, None, SW_SHOWNORMAL);
    }
}

/// SEGURIDAD: las claves solo viven en el Administrador de credenciales de Windows.
pub struct Credenciales;

fn destino(p: APIProvider) -> HSTRING {
    HSTRING::from(format!("app.gorrion.Gorrion/{}", p.name()))
}

fn cerrado(e: windows::core::Error) -> Fallo {
    informe("llavero", &e.code().0);
    Fallo::di(t("No se pudo guardar la clave", "Could not save the key"))
}

impl Llavero for Credenciales {
    fn hay(&self, p: APIProvider) -> bool {
        self.leer(p).is_some()
    }

    fn leer(&self, p: APIProvider) -> Option<String> {
        unsafe {
            let mut c: *mut CREDENTIALW = std::ptr::null_mut();
            CredReadW(&destino(p), CRED_TYPE_GENERIC, None, &mut c).ok()?;
            let r = &*c;
            let clave = (!r.CredentialBlob.is_null())
                .then(|| std::slice::from_raw_parts(r.CredentialBlob, r.CredentialBlobSize as usize).to_vec())
                .and_then(|b| String::from_utf8(b).ok());
            CredFree(c.cast());
            clave.filter(|s| !s.is_empty())
        }
    }

    fn guardar(&self, p: APIProvider, clave: Option<&str>) -> Res<()> {
        let nombre = destino(p);
        unsafe {
            let Some(k) = clave else {
                return match CredDeleteW(&nombre, CRED_TYPE_GENERIC, None) {
                    Err(e) if e.code() != NO_ESTA => Err(cerrado(e)),
                    _ => Ok(()),
                };
            };
            let c = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: PWSTR(nombre.as_ptr().cast_mut()),
                CredentialBlobSize: k.len() as u32,
                CredentialBlob: k.as_ptr().cast_mut(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                UserName: PWSTR(w!("Gorrion").as_ptr().cast_mut()),
                ..Default::default()
            };
            CredWriteW(&c, 0).map_err(cerrado)
        }
    }
}

#[derive(Default)]
pub struct Equipo(Mutex<Option<isize>>);

impl Sesion for Equipo {
    fn arrancar_solo(&self, activo: bool) -> Res<()> {
        unsafe {
            if !activo {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), w!("Gorrion"));
                return Ok(());
            }
            let orden = HSTRING::from(format!("\"{}\" --oculta", std::env::current_exe()?.display()));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(RUN),
                w!("Gorrion"),
                REG_SZ.0,
                Some(orden.as_ptr().cast()),
                (orden.len() as u32 + 1) * 2,
            )
            .ok()
            .map_err(|e| {
                informe("arranque", &e);
                Fallo::general()
            })
        }
    }

    fn despierto(&self, activo: bool) {
        let mut d = self.0.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            if activo && d.is_none() {
                let motivo = REASON_CONTEXT {
                    Version: 0,
                    Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
                    Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(w!("Gorrion").as_ptr().cast_mut()) },
                };
                if let Ok(h) = PowerCreateRequest(&motivo) {
                    let _ = PowerSetRequest(h, PowerRequestSystemRequired);
                    *d = Some(h.0 as isize);
                }
            } else if !activo && let Some(h) = d.take() {
                let h = HANDLE(h as *mut _);
                let _ = PowerClearRequest(h, PowerRequestSystemRequired);
                let _ = CloseHandle(h);
            }
        }
    }

    fn memoria(&self) -> u64 {
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { m.ullTotalPhys } else { 8 << 30 }
    }

    fn capacidades(&self) -> Capabilities {
        Capabilities { desktop: "Windows".into(), ..Default::default() }
    }
}
