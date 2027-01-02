use gorrion_nucleo::{
    contrato::AudioDevice,
    fallo::{Fallo, Res},
    idioma::t,
    plataforma::{Altavoz, Avisar, Microfonos, Recibir, Salida, Toma},
};
use pulseaudio::protocol::{self as pa, Command};
use std::{
    ffi::CString,
    io::{BufReader, Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::Mutex,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

fn sin_micro() -> Fallo {
    Fallo::di(t("Sin micrófono", "No microphone"))
}

fn roto<E: std::fmt::Display>(e: E) -> Fallo {
    gorrion_nucleo::fallo::informe("audio", &e);
    Fallo::di(t("No llega audio", "No audio received"))
}

struct Cable {
    toma: BufReader<UnixStream>,
    version: u16,
    turno: u32,
}

impl Cable {
    fn abrir() -> Res<Self> {
        let ruta = pulseaudio::socket_path_from_env().ok_or_else(sin_micro)?;
        let s = UnixStream::connect(ruta).map_err(roto)?;
        s.set_read_timeout(Some(Duration::from_secs(3))).map_err(roto)?;
        s.set_write_timeout(Some(Duration::from_secs(3))).map_err(roto)?;
        let cookie =
            pulseaudio::cookie_path_from_env().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        let mut yo = Self { toma: BufReader::new(s), version: pa::MAX_VERSION, turno: 0 };
        let r: pa::AuthReply = yo.pedir(Command::Auth(pa::AuthParams {
            version: pa::MAX_VERSION,
            supports_shm: false,
            supports_memfd: false,
            cookie,
        }))?;
        yo.version = pa::MAX_VERSION.min(r.version);
        let mut props = pa::Props::new();
        props.set(pa::Prop::ApplicationName, c"Gorrión");
        props.set(pa::Prop::ApplicationId, c"app.gorrion.Gorrion");
        let _: pa::SetClientNameReply = yo.pedir(Command::SetClientName(props))?;
        Ok(yo)
    }

    fn mandar(&mut self, c: &Command) -> Res<()> {
        self.turno += 1;
        pa::write_command_message(self.toma.get_mut(), self.turno, c, self.version).map_err(roto)
    }

    fn pedir<R: pa::CommandReply + pa::TagStructRead>(&mut self, c: Command) -> Res<R> {
        self.mandar(&c)?;
        pa::read_reply_message::<R>(&mut self.toma, self.version).map(|(_, r)| r).map_err(roto)
    }

    fn hacer(&mut self, c: Command) -> Res<()> {
        self.mandar(&c)?;
        pa::read_ack_message(&mut self.toma).map(|_| ()).map_err(roto)
    }

    fn hay(&self, ms: i32) -> bool {
        if !self.toma.buffer().is_empty() {
            return true;
        }
        let mut p = libc::pollfd { fd: self.toma.get_ref().as_raw_fd(), events: libc::POLLIN, revents: 0 };
        unsafe { libc::poll(&mut p, 1, ms) > 0 }
    }
}

fn texto(c: &CString) -> String {
    c.to_string_lossy().into_owned()
}

fn mono(ritmo: usize) -> pa::SampleSpec {
    pa::SampleSpec { format: pa::SampleFormat::Float32Le, channels: 1, sample_rate: ritmo as u32 }
}

fn mapa() -> pa::ChannelMap {
    pa::ChannelMap::new([pa::ChannelPosition::Mono])
}

fn inalambrica(props: &pa::Props) -> bool {
    props.get(pa::Prop::DeviceBus).is_some_and(|v| v.starts_with(b"bluetooth"))
}

fn habitual(c: &mut Cable) -> Res<CString> {
    c.pedir::<pa::ServerInfo>(Command::GetServerInfo)?.default_source_name.ok_or_else(sin_micro)
}

#[derive(Default)]
pub struct Audio {
    cable: Mutex<Option<Cable>>,
}

struct TomaPulse {
    corte: UnixStream,
    hilo: Option<JoinHandle<()>>,
    inalambrica: bool,
}

impl Toma for TomaPulse {
    fn inalambrica(&self) -> bool {
        self.inalambrica
    }
}

impl Drop for TomaPulse {
    fn drop(&mut self) {
        let _ = self.corte.shutdown(std::net::Shutdown::Both);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

impl Microfonos for Audio {
    fn lista(&self) -> Vec<AudioDevice> {
        let fuentes: Vec<pa::SourceInfo> =
            Cable::abrir().and_then(|mut c| c.pedir(Command::GetSourceInfoList)).unwrap_or_default();
        fuentes
            .iter()
            .filter(|s| s.monitor_of_sink_index.is_none())
            .map(|s| AudioDevice {
                id: texto(&s.name),
                name: s.description.as_ref().map(texto).unwrap_or_else(|| texto(&s.name)),
            })
            .collect()
    }

    fn abrir(&self, id: Option<&str>, mut recibir: Recibir, cambio: Avisar) -> Res<Box<dyn Toma>> {
        let mut c = Cable::abrir()?;
        let nombre = match id {
            Some(i) => CString::new(i).map_err(roto)?,
            None => habitual(&mut c)?,
        };
        let info: pa::SourceInfo = c.pedir(Command::GetSourceInfo(pa::GetSourceInfo {
            name: Some(nombre.clone()),
            ..Default::default()
        }))?;
        if info.monitor_of_sink_index.is_some() {
            return Err(sin_micro());
        }
        let mut props = pa::Props::new();
        props.set(pa::Prop::MediaName, c"Gorrión");
        let flujo: pa::CreateRecordStreamReply =
            c.pedir(Command::CreateRecordStream(pa::RecordStreamParams {
                sample_spec: mono(16000),
                channel_map: mapa(),
                source_name: Some(nombre.clone()),
                buffer_attr: pa::stream::BufferAttr { fragment_size: 1280, ..Default::default() },
                flags: pa::stream::StreamFlags { adjust_latency: true, ..Default::default() },
                props,
                ..Default::default()
            }))?;
        c.mandar(&Command::Subscribe(pa::SubscriptionMask::SERVER))?;
        c.toma.get_ref().set_read_timeout(None).map_err(roto)?;
        let corte = c.toma.get_ref().try_clone().map_err(roto)?;
        let fijo = id.is_some();
        let hilo = thread::Builder::new()
            .name("micrófono".into())
            .spawn(move || {
                let mut datos = Vec::new();
                let mut muestras = Vec::new();
                while let Ok(d) = pa::read_descriptor(&mut c.toma) {
                    if d.channel == u32::MAX {
                        let Ok((_, orden)) = Command::read_tag_prefixed(&mut c.toma, c.version) else { break };
                        let otro = match orden {
                            Command::RecordStreamKilled(_) => true,
                            Command::SubscribeEvent(_) if !fijo => {
                                Cable::abrir().and_then(|mut c| habitual(&mut c)).is_ok_and(|h| h != nombre)
                            }
                            _ => false,
                        };
                        if otro {
                            cambio();
                        }
                        continue;
                    }
                    datos.resize(d.length as usize, 0);
                    if c.toma.read_exact(&mut datos).is_err() {
                        break;
                    }
                    if d.channel == flujo.channel {
                        muestras.clear();
                        muestras.extend(
                            datos.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).map(|v| {
                                if v.is_finite() { v } else { 0.0 }
                            }),
                        );
                        recibir(&muestras);
                    }
                }
                cambio();
            })
            .map_err(roto)?;
        Ok(Box::new(TomaPulse { corte, hilo: Some(hilo), inalambrica: inalambrica(&info.props) }))
    }
}

impl Audio {
    fn con<T>(&self, f: impl Fn(&mut Cable) -> Res<T>) -> Option<T> {
        let mut dentro = self.cable.lock().unwrap_or_else(|e| e.into_inner());
        for _ in 0..2 {
            if dentro.is_none() {
                *dentro = Cable::abrir().ok();
            }
            match f(dentro.as_mut()?) {
                Ok(v) => return Some(v),
                Err(_) => *dentro = None,
            }
        }
        None
    }

    fn salida(c: &mut Cable, uid: Option<&str>) -> Res<pa::SinkInfo> {
        let name = match uid {
            Some(u) => CString::new(u).map_err(roto)?,
            None => c
                .pedir::<pa::ServerInfo>(Command::GetServerInfo)?
                .default_sink_name
                .ok_or_else(Fallo::general)?,
        };
        c.pedir(Command::GetSinkInfo(pa::GetSinkInfo { name: Some(name), ..Default::default() }))
    }
}

const PLENO: f32 = 65536.0;

impl Altavoz for Audio {
    fn leer(&self, uid: Option<&str>) -> Option<Salida> {
        self.con(|c| {
            let s = Self::salida(c, uid)?;
            let alto = s.cvolume.channels().iter().map(|v| v.as_u32()).max().unwrap_or(0);
            Ok(Salida {
                uid: texto(&s.name),
                volumen: alto as f32 / PLENO,
                silencio: s.muted,
                suena: s.state == pa::SinkState::Running,
                auriculares: inalambrica(&s.props),
            })
        })
    }

    fn volumen(&self, uid: &str, valor: f32) -> bool {
        self.con(|c| {
            let s = Self::salida(c, Some(uid))?;
            let alto = s.cvolume.channels().iter().map(|v| v.as_u32()).max().unwrap_or(0);
            let mut volume = pa::ChannelVolume::empty();
            // CRÍTICO: a cero se pierde el reparto entre canales y ya no hay de dónde volver a subir.
            let valor = valor.max(0.01);
            for v in s.cvolume.channels() {
                let equilibrio = if alto == 0 { 1.0 } else { v.as_u32() as f32 / alto as f32 };
                volume.push(pa::Volume::from_u32_clamped((valor * equilibrio * PLENO).round() as u32));
            }
            c.hacer(Command::SetSinkVolume(pa::SetDeviceVolumeParams {
                device_index: Some(s.index),
                device_name: None,
                volume,
            }))
        })
        .is_some()
    }

    fn silencio(&self, uid: &str, valor: bool) -> bool {
        self.con(|c| {
            c.hacer(Command::SetSinkMute(pa::SetDeviceMuteParams {
                device_index: None,
                device_name: CString::new(uid).ok(),
                mute: valor,
            }))
        })
        .is_some()
    }

    fn sonar(&self, x: &[f32], ritmo: usize, volumen: f32, seguir: &mut dyn FnMut(usize) -> bool) -> Res<()> {
        let mut c = Cable::abrir()?;
        let mut props = pa::Props::new();
        props.set(pa::Prop::MediaName, c"Gorrión");
        let largo = (ritmo * 4 / 10) as u32;
        let flujo: pa::CreatePlaybackStreamReply =
            c.pedir(Command::CreatePlaybackStream(pa::PlaybackStreamParams {
                sample_spec: mono(ritmo),
                channel_map: mapa(),
                cvolume: Some(pa::ChannelVolume::norm(1)),
                buffer_attr: pa::stream::BufferAttr {
                    max_length: u32::MAX,
                    target_length: largo,
                    pre_buffering: 0,
                    minimum_request_length: largo / 4,
                    ..Default::default()
                },
                flags: pa::stream::StreamFlags { adjust_latency: true, ..Default::default() },
                props,
                ..Default::default()
            }))?;
        let inicio = Instant::now();
        let mut enviado = 0usize;
        let mut buf: Vec<u8> = Vec::new();
        let mut enviar = |c: &mut Cable, n: usize, enviado: &mut usize| -> Res<()> {
            let muestras = (n / 4).min(x.len() - *enviado);
            if muestras > 0 {
                buf.clear();
                buf.reserve(muestras * 4);
                for &v in &x[*enviado..*enviado + muestras] {
                    buf.extend_from_slice(&(v * volumen).to_le_bytes());
                }
                let d = pa::Descriptor { length: buf.len() as u32, channel: flujo.channel, offset: 0, flags: pa::DescriptorFlags::empty() };
                pa::write_descriptor(c.toma.get_mut(), &d).map_err(roto)?;
                c.toma.get_mut().write_all(&buf).map_err(roto)?;
                *enviado += muestras;
            }
            Ok(())
        };
        enviar(&mut c, flujo.requested_bytes as usize, &mut enviado)?;
        loop {
            let i = ((inicio.elapsed().as_secs_f64() - 0.05).max(0.0) * ritmo as f64) as usize;
            if !seguir(i.min(enviado)) || i >= x.len() + ritmo / 20 {
                return Ok(());
            }
            while c.hay(20) {
                let d = pa::read_descriptor(&mut c.toma).map_err(roto)?;
                if d.channel != u32::MAX {
                    let mut resto = vec![0; d.length as usize];
                    c.toma.read_exact(&mut resto).map_err(roto)?;
                    continue;
                }
                let (_, orden) = Command::read_tag_prefixed(&mut c.toma, c.version).map_err(roto)?;
                match orden {
                    Command::Request(r) if r.channel == flujo.channel => {
                        enviar(&mut c, r.length as usize, &mut enviado)?
                    }
                    Command::PlaybackStreamKilled(_) => return Err(Fallo::general()),
                    _ => {}
                }
                if !c.toma.buffer().is_empty() {
                    continue;
                }
                break;
            }
        }
    }
}
