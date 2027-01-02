use gorrion_nucleo::{
    contrato::{AudioDevice, PermissionState},
    fallo::{Fallo, Res, informe},
    idioma::t,
    plataforma::{Altavoz, Avisar, Microfonos, Recibir, Salida, Toma},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    thread::{self, JoinHandle},
};
use wasapi::{
    DeviceEnumerator, DeviceEventCallbacks, DeviceState, Direction, Role, SampleType, StreamMode, WaveFormat,
};
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{
            Endpoints::{IAudioEndpointVolume, IAudioMeterInformation},
            IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender,
        },
        System::Com::{CLSCTX_ALL, CoCreateInstance, STGM_READ},
    },
    core::{GUID, HSTRING},
};

const BUS: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 24 };

fn sin_micro() -> Fallo {
    Fallo::di(t("Sin micrófono", "No microphone"))
}

fn roto<E: std::fmt::Display>(e: E) -> Fallo {
    informe("audio", &e);
    Fallo::di(t("No llega audio", "No audio received"))
}

pub fn com() {
    thread_local!(static PUESTO: () = { let _ = wasapi::initialize_mta(); });
    PUESTO.with(|()| ());
}

fn bluetooth(d: &IMMDevice) -> bool {
    unsafe {
        d.OpenPropertyStore(STGM_READ)
            .and_then(|p| p.GetValue(&BUS))
            .is_ok_and(|v| v.to_string().to_uppercase().starts_with("BTH"))
    }
}

struct TomaWasapi {
    corte: Arc<AtomicBool>,
    hilo: Option<JoinHandle<()>>,
    inalambrica: bool,
}

impl Toma for TomaWasapi {
    fn inalambrica(&self) -> bool {
        self.inalambrica
    }
}

impl Drop for TomaWasapi {
    fn drop(&mut self) {
        self.corte.store(true, Ordering::Relaxed);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

pub struct Audio;

fn formato(ritmo: usize) -> WaveFormat {
    WaveFormat::new(32, 32, SampleType::Float, ritmo, 1, None)
}

fn grabar(
    id: Option<String>, mut recibir: Recibir, cambio: Avisar, corte: &AtomicBool,
    lista: &mut dyn FnMut(Res<bool>),
) -> Res<()> {
    com();
    let e = DeviceEnumerator::new().map_err(roto)?;
    let d = match &id {
        Some(i) => e.get_device(i),
        None => e.get_default_device_for_role(Direction::Capture, Role::Console),
    }
    .map_err(|_| sin_micro())?;
    let propio = d.get_id().map_err(roto)?;
    let mut c = d.get_iaudioclient().map_err(roto)?;
    c.initialize_client(
        &formato(16000),
        Direction::Capture,
        StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 2_000_000 },
        None,
    )
    .map_err(roto)?;
    let toque = c.set_get_eventhandle().map_err(roto)?;
    let lee = c.get_audiocaptureclient().map_err(roto)?;
    let cambiado = Arc::new(AtomicBool::new(false));
    let mut avisos = DeviceEventCallbacks::new();
    let (fuera, suyo) = (cambiado.clone(), propio.clone());
    avisos.set_device_state_callback(move |d, estado| {
        if d == suyo && !matches!(estado, DeviceState::Active) {
            fuera.store(true, Ordering::Relaxed);
        }
    });
    if id.is_none() {
        let (otro, suyo) = (cambiado.clone(), propio.clone());
        avisos.set_default_device_callback(move |direccion, papel, nuevo| {
            if direccion == Direction::Capture && papel == Role::Console && nuevo.as_ref() != Some(&suyo) {
                otro.store(true, Ordering::Relaxed);
            }
        });
    }
    let _atento = e.register_notification_callback(avisos).ok();
    c.start_stream().map_err(roto)?;
    lista(Ok(bluetooth(d.as_immdevice())));
    let mut bytes = std::collections::VecDeque::new();
    let mut muestras = Vec::new();
    while !corte.load(Ordering::Relaxed) {
        if cambiado.swap(false, Ordering::Relaxed) {
            cambio();
        }
        let _ = toque.wait_for_event(100);
        while lee.get_next_packet_size().map_err(roto)?.unwrap_or(0) > 0 {
            lee.read_from_device_to_deque(&mut bytes).map_err(roto)?;
        }
        if !bytes.is_empty() {
            muestras.clear();
            muestras.extend(
                bytes.make_contiguous().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).map(|v| {
                    if v.is_finite() { v } else { 0.0 }
                }),
            );
            bytes.clear();
            recibir(&muestras);
        }
    }
    let _ = c.stop_stream();
    Ok(())
}

impl Microfonos for Audio {
    fn lista(&self) -> Vec<AudioDevice> {
        com();
        let todos = || -> Result<Vec<AudioDevice>, wasapi::WasapiError> {
            let c = DeviceEnumerator::new()?.get_device_collection(Direction::Capture)?;
            Ok(c.into_iter()
                .flatten()
                .filter_map(|d| Some(AudioDevice { id: d.get_id().ok()?, name: d.get_friendlyname().ok()? }))
                .collect())
        };
        todos().unwrap_or_default()
    }

    fn abrir(&self, id: Option<&str>, recibir: Recibir, cambio: Avisar) -> Res<Box<dyn Toma>> {
        if self.permiso() == PermissionState::Denied {
            return Err(Fallo::di(t("Sin permiso de micrófono", "Microphone access denied")));
        }
        let corte = Arc::new(AtomicBool::new(false));
        let (tx, rx) = channel();
        let (id, para, aviso) = (id.map(str::to_owned), corte.clone(), cambio.clone());
        let hilo = thread::Builder::new().name("micrófono".into()).spawn(move || {
            let mut empezo = false;
            let r = grabar(id, recibir, cambio, &para, &mut |r| {
                empezo = true;
                let _ = tx.send(r);
            });
            if let Err(e) = r {
                if empezo {
                    aviso();
                } else {
                    let _ = tx.send(Err(e));
                }
            }
        })?;
        let inalambrica = rx.recv().map_err(|_| sin_micro())??;
        Ok(Box::new(TomaWasapi { corte, hilo: Some(hilo), inalambrica }))
    }

    fn permiso(&self) -> PermissionState {
        let raiz = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
        let negado = [raiz.to_string(), format!(r"{raiz}\NonPackaged")]
            .iter()
            .any(|k| super::sesion::leer_registro(k, "Value").as_deref() == Some("Deny"));
        if negado { PermissionState::Denied } else { PermissionState::Granted }
    }

    fn pedir_permiso(&self) {
        super::sesion::abrir_enlace("ms-settings:privacy-microphone");
    }
}

fn salida(uid: Option<&str>) -> windows::core::Result<IMMDevice> {
    com();
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        match uid {
            Some(u) => e.GetDevice(&HSTRING::from(u)),
            None => e.GetDefaultAudioEndpoint(eRender, eConsole),
        }
    }
}

fn mando(uid: Option<&str>) -> windows::core::Result<(IMMDevice, IAudioEndpointVolume)> {
    let d = salida(uid)?;
    let v = unsafe { d.Activate(CLSCTX_ALL, None)? };
    Ok((d, v))
}

impl Altavoz for Audio {
    fn leer(&self, uid: Option<&str>) -> Option<Salida> {
        let (d, v) = mando(uid).ok()?;
        unsafe {
            let id = d.GetId().ok()?;
            let texto = id.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
            let metro: windows::core::Result<IAudioMeterInformation> = d.Activate(CLSCTX_ALL, None);
            Some(Salida {
                uid: texto?,
                volumen: v.GetMasterVolumeLevelScalar().ok()?,
                silencio: v.GetMute().ok()?.as_bool(),
                suena: metro.and_then(|m| m.GetPeakValue()).is_ok_and(|p| p > 0.0001),
                auriculares: bluetooth(&d),
            })
        }
    }

    /// CRÍTICO: a cero se pierde el reparto entre canales. El silencio lo pone `silencio`.
    fn volumen(&self, uid: &str, valor: f32) -> bool {
        mando(Some(uid))
            .and_then(|(_, v)| unsafe { v.SetMasterVolumeLevelScalar(valor.clamp(0.01, 1.0), std::ptr::null()) })
            .is_ok()
    }

    fn silencio(&self, uid: &str, valor: bool) -> bool {
        mando(Some(uid)).and_then(|(_, v)| unsafe { v.SetMute(valor, std::ptr::null()) }).is_ok()
    }

    fn sonar(&self, x: &[f32], ritmo: usize, volumen: f32, seguir: &mut dyn FnMut(usize) -> bool) -> Res<()> {
        com();
        let d = DeviceEnumerator::new()
            .and_then(|e| e.get_default_device(Direction::Render))
            .map_err(|e| {
                informe("sonido", &e);
                Fallo::general()
            })?;
        let mut c = d.get_iaudioclient().map_err(roto)?;
        c.initialize_client(
            &formato(ritmo),
            Direction::Render,
            StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 1_000_000 },
        None,
        )
        .map_err(roto)?;
        let toque = c.set_get_eventhandle().map_err(roto)?;
        let escribe = c.get_audiorenderclient().map_err(roto)?;
        let mut buf: Vec<u8> = Vec::new();
        let mut enviado = 0;
        let mut empezado = false;
        loop {
            let libre = c.get_available_space_in_frames().map_err(roto)? as usize;
            let n = libre.min(x.len() - enviado);
            if n > 0 {
                buf.clear();
                buf.reserve(n * 4);
                for &v in &x[enviado..enviado + n] {
                    buf.extend_from_slice(&(v * volumen).to_le_bytes());
                }
                escribe.write_to_device(&buf, None).map_err(roto)?;
                enviado += n;
            }
            if !empezado {
                c.start_stream().map_err(roto)?;
                empezado = true;
            }
            let espera = c.get_current_padding().map_err(roto)? as usize;
            if !seguir(enviado.saturating_sub(espera)) || (enviado == x.len() && espera == 0) {
                let _ = c.stop_stream();
                return Ok(());
            }
            let _ = toque.wait_for_event(60);
        }
    }
}
