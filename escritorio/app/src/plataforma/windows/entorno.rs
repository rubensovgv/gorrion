use windows::{
    Win32::{
        Globalization::GetUserDefaultUILanguage,
        System::{
            Console::{ATTACH_PARENT_PROCESS, AttachConsole},
            Memory::{GetProcessHeap, HEAP_FLAGS, HeapCompact},
            Threading::{GetCurrentProcess, SetProcessWorkingSetSize},
        },
        UI::WindowsAndMessaging::{
            MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
            SystemParametersInfoW,
        },
    },
    core::{BOOL, HSTRING, w},
};

const ESPANOL: u16 = 0x0A;

pub fn idioma() -> Option<String> {
    let propio = unsafe { GetUserDefaultUILanguage() } & 0x3FF;
    Some(if propio == ESPANOL { "es" } else { "en" }.into())
}

pub fn movimiento_reducido() -> bool {
    let mut anima = BOOL(1);
    let sin = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    let r = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut anima).cast()), sin) };
    r.is_ok() && !anima.as_bool()
}

pub fn aviso_grave(texto: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(texto), w!("Gorrión"), MB_OK | MB_ICONERROR | MB_SETFOREGROUND) };
}

pub fn consola() {
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

pub fn soltar_memoria() {
    unsafe {
        if let Ok(h) = GetProcessHeap() {
            let _ = HeapCompact(h, HEAP_FLAGS(0));
        }
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub fn al_terminar(_: impl FnOnce() + Send + 'static) {}

pub fn presentarse() {}
