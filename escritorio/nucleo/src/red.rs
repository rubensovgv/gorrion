use std::{
    io::Read,
    sync::{Arc, OnceLock},
    time::Duration,
};

#[derive(Clone, Debug, Default)]
pub struct Peticion {
    pub metodo: &'static str,
    pub url: String,
    pub cabeceras: Vec<(&'static str, String)>,
    pub cuerpo: Vec<u8>,
    pub plazo: f64,
}

impl Peticion {
    pub fn nueva(metodo: &'static str, url: &str, plazo: f64) -> Self {
        Self { metodo, url: url.into(), plazo, ..Self::default() }
    }

    pub fn con(mut self, nombre: &'static str, valor: impl Into<String>) -> Self {
        self.cabeceras.push((nombre, valor.into()));
        self
    }
}

#[derive(Clone, Debug, Default)]
pub struct Respuesta {
    pub codigo: u16,
    pub cabeceras: Vec<(String, String)>,
    pub cuerpo: Vec<u8>,
}

impl Respuesta {
    pub fn cabecera(&self, nombre: &str) -> Option<&str> {
        self.cabeceras.iter().find(|(n, _)| n.eq_ignore_ascii_case(nombre)).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FalloRed {
    Plazo,
    Cortada,
    SinConexion,
}

pub trait Red: Send + Sync {
    fn enviar(&self, peticion: &Peticion) -> Result<Respuesta, FalloRed>;
    fn abrir(&self, url: &str, desde: u64) -> Result<Flujo, FalloRed>;
}

pub struct Flujo {
    pub codigo: u16,
    pub rango: Option<String>,
    pub datos: Box<dyn Read + Send>,
}

pub struct Internet(OnceLock<ureq::Agent>);

impl Internet {
    pub fn nueva() -> Arc<dyn Red> {
        Arc::new(Self(OnceLock::new()))
    }

    #[allow(deprecated)]
    fn agente(&self) -> &ureq::Agent {
        self.0.get_or_init(|| {
            let config = ureq::Agent::config_builder()
                .http_status_as_error(false)
                .timeout_connect(Some(Duration::from_secs(10)))
                .user_agent(concat!("Gorrion/", env!("CARGO_PKG_VERSION")))
                .https_only(true)
                .tls_config(
                    ureq::tls::TlsConfig::builder()
                        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
                        .build(),
                )
                .build();
            config.into()
        })
    }
}

fn traducir(e: ureq::Error) -> FalloRed {
    match e {
        ureq::Error::Timeout(ureq::Timeout::Connect | ureq::Timeout::Resolve) => FalloRed::SinConexion,
        ureq::Error::Timeout(_) => FalloRed::Plazo,
        ureq::Error::Io(e) => match e.kind() {
            std::io::ErrorKind::TimedOut => FalloRed::Plazo,
            std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::ConnectionAborted
            | std::io::ErrorKind::BrokenPipe
            | std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::ConnectionRefused => FalloRed::Cortada,
            _ => FalloRed::SinConexion,
        },
        ureq::Error::Protocol(_) | ureq::Error::ConnectionFailed => FalloRed::Cortada,
        _ => FalloRed::SinConexion,
    }
}

impl Red for Internet {
    fn enviar(&self, p: &Peticion) -> Result<Respuesta, FalloRed> {
        let mut r = ureq::http::Request::builder().method(p.metodo).uri(&p.url);
        for (nombre, valor) in &p.cabeceras {
            r = r.header(*nombre, valor);
        }
        let plazo = Some(Duration::from_secs_f64(p.plazo.max(1.0)));
        let agente = self.agente();
        let respuesta = if p.cuerpo.is_empty() {
            let r = r.body(()).map_err(|_| FalloRed::SinConexion)?;
            agente.run(agente.configure_request(r).timeout_global(plazo).build())
        } else {
            let r = r.body(p.cuerpo.as_slice()).map_err(|_| FalloRed::SinConexion)?;
            agente.run(agente.configure_request(r).timeout_global(plazo).build())
        }
        .map_err(traducir)?;
        let (partes, mut cuerpo) = respuesta.into_parts();
        Ok(Respuesta {
            codigo: partes.status.as_u16(),
            cabeceras: partes
                .headers
                .iter()
                .filter_map(|(n, v)| Some((n.to_string(), v.to_str().ok()?.to_string())))
                .collect(),
            cuerpo: cuerpo.with_config().limit(16_000_001).read_to_vec().map_err(traducir)?,
        })
    }

    fn abrir(&self, url: &str, desde: u64) -> Result<Flujo, FalloRed> {
        let respuesta = self
            .agente()
            .get(url)
            .header("Range", format!("bytes={desde}-"))
            .config()
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_recv_body(None)
            .build()
            .call()
            .map_err(traducir)?;
        let codigo = respuesta.status().as_u16();
        let rango =
            respuesta.headers().get("content-range").and_then(|v| v.to_str().ok()).map(String::from);
        Ok(Flujo { codigo, rango, datos: Box::new(respuesta.into_body().into_reader()) })
    }
}
