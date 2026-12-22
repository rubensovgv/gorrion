use std::{env, fs, path::PathBuf, time::Instant};

fn main() {
    let mut args = env::args_os().skip(1).map(PathBuf::from);
    let (carpeta, modelo, audio) = (args.next().unwrap(), args.next().unwrap(), args.next().unwrap());
    let hilos = args.next().and_then(|v| v.to_str()?.parse().ok()).unwrap_or(4);
    println!("motor {} · {}", gorrion_motor::iniciar(&carpeta), gorrion_motor::procesador());
    let bytes = fs::read(audio).unwrap();
    let datos = bytes.windows(4).position(|v| v == b"data").unwrap() + 8;
    let x: Vec<f32> =
        bytes[datos..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
    let t = Instant::now();
    if modelo.to_string_lossy().contains("parakeet") {
        let mut m = gorrion_motor::Parakeet::abrir(&modelo).unwrap();
        println!("abrir {:?}", t.elapsed());
        for _ in 0..2 {
            let t = Instant::now();
            println!("{:?}", m.escuchar(&x, hilos, &|| false));
            println!("{:?} para {:.1} s", t.elapsed(), x.len() as f32 / 16000.0);
        }
    } else {
        let mut m = gorrion_motor::Whisper::abrir(&modelo).unwrap();
        println!("abrir {:?}", t.elapsed());
        let t = Instant::now();
        for s in m.escuchar(&x, "es", "", 0.0, hilos, &|| false).unwrap() {
            println!("{} {} {:.2} {:.2} {}", s.desde, s.hasta, s.media, s.silencio, s.texto);
        }
        println!("{:?} para {:.1} s", t.elapsed(), x.len() as f32 / 16000.0);
    }
}
