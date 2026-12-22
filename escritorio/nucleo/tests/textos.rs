mod comun;
use comun::{voz, voz_de};
use gorrion_nucleo::{
    audio,
    captura::Cinta,
    contrato::DictionaryTerm,
    palabras::{corregir, pista},
    voz::{analizar, colapsar, dudoso, en_bucle, final_confirmado, limpiar, probabilidades},
};
use std::io::{Cursor, Error, Seek, SeekFrom, Write};

fn terminos(lista: &[&str]) -> Vec<DictionaryTerm> {
    lista.iter().map(|t| DictionaryTerm::new(t)).collect()
}

fn corrige(texto: &str, terms: &[DictionaryTerm], fillers: bool) -> String {
    corregir(texto, terms, fillers).0
}

#[test]
fn diccionario() {
    let mut terms = terminos(&[
        "Papelink", "Musiksbox", "commiteado", "pusheando", "Supabase", "Kie", "Ram", "skill", "UI", "A/B",
        "ABO", "ONU", "hero section", "Claude Code",
    ]);
    for t in &mut terms {
        t.sounds_like = vec![t.term.to_lowercase()];
    }
    terms[0].sounds_like.push("papel ink".into());
    let igual = "Creo que aquí hay un gran cambio. Quiero que me digas cómo hacer una prueba.";
    assert_eq!(corrige(igual, &terms, true), igual);
    for (entra, sale) in [
        ("Papel ink, musiks box.", "Papelink, Musiksbox."),
        ("He comiteado y estoy puseando.", "He commiteado y estoy pusheando."),
        ("Supa base y Claude code.", "Supabase y Claude Code."),
        ("kie, ram, ui, a/b, abo, onu.", "Kie, Ram, UI, A/B, ABO, ONU."),
        ("Una hero section.", "Una hero section."),
        ("Comiteado.", "Commiteado."),
        ("Eh, vamos, mmm a casa.", "Vamos, a casa."),
    ] {
        assert_eq!(corrige(entra, &terms, true), sale);
    }
    let mut alias = terminos(&["Claude Code"]);
    alias[0].sounds_like = vec!["clod cod".into()];
    assert_eq!(corrige("¿Uso clod cod?", &alias, false), "¿Uso Claude Code?");
    let muchos: Vec<_> = terms.iter().chain(&terms).chain(&terms).cloned().collect();
    assert!(pista(&muchos).len() <= 224);
}

#[test]
fn palabras_corrientes() {
    let terms = terminos(&["Notion", "Cursor", "Musiks+", "Meta"]);
    let frase = "La noción de cursos y gráficos es mi meta.";
    assert_eq!(corrige(frase, &terms, true), frase);
    for (a, b) in [("¿eh?", ""), ("Eh.", ""), ("Uh-huh", "Uh-huh"), ("um, uhm, er, yes", "yes")] {
        assert_eq!(corrige(a, &[], true), b);
    }
    let marcas = terminos(&["Klaviyo", "Etxeberria", "Ram", "Kie", "skill"]);
    assert_eq!(
        corrige("clavillo y Echeverria, que gran día aquí.", &marcas, false),
        "clavillo y Etxeberria, que gran día aquí."
    );
    let clavillo = "Golpeó el clavillo con un martillo.";
    assert_eq!(corrige(clavillo, &marcas, false), clavillo);
}

#[test]
fn pista_cerrada() {
    assert!(pista(&[]).is_empty());
    assert!(pista(&terminos(&["Papelink", "Vercel"])).ends_with("Vercel."));
    let larga = "á".repeat(111) + "a";
    let limite = pista(&terminos(&[&larga, "b"]));
    assert!(limite.len() == 224 && limite.ends_with('.'));
    assert_eq!(pista(&terminos(&["Texto."])), "Texto.");
}

#[test]
fn bucles_y_numeros() {
    for f in ["Voy a comprar una casa en la playa. ", "Voy a comprar pan en la tienda nueva. "] {
        assert!(dudoso(&format!("Tengo un plan para hoy. {}", f.repeat(3)), 8.0));
    }
    for n in ["uno ".repeat(20), "2024 ".repeat(20), "1 2 3 4 5 ".repeat(12)] {
        assert!(dudoso(&n, 8.0));
        assert_eq!(colapsar(&n), n);
    }
    for n in ["1234 0000 0000 0000 0000", "cero cero cero cero siete"] {
        assert!(!dudoso(n, 1.0));
    }
    for f in [
        "zero zero zero zero zero zero zero zero seven",
        "two two two two three four five six",
        "mi cuenta es la 1234 0000 0000 0000 0000 gracias por todo",
        "no, no, no, no, eso no es lo que quiero decir",
        "el código es cero cero cero cero siete y ya está",
        "punto cero punto cero punto cero punto cero punto uno",
    ] {
        assert_eq!(colapsar(f), f);
    }
    assert_eq!(colapsar(&"larga frase inventada ".repeat(10)), "larga frase inventada");
    assert!(dudoso("lalalalalalalala", 1.0));
    assert!(dudoso("Acordamos la fecha de entrega. La fecha de entrega.", 1.0));
    let curso: Vec<_> =
        (0..4).map(|n| format!("Y ahora vamos con el siguiente punto número {n} del curso.")).collect();
    assert!(!en_bucle(&curso.join(" "), 80.0));
}

#[test]
fn finales_inventados() {
    assert_eq!(limpiar("Hola. Gracias por ver el vídeo.", true), "Hola.");
    assert_eq!(limpiar("Thank you for watching.", false), "");
    assert_eq!(limpiar("Hola ¿", false), "Hola");
    assert_eq!(limpiar("...¿", false), "");
    let t = "hola a todos hoy vamos a ver el informe del mes y luego llamamos a Marta";
    assert!(!final_confirmado(t, "hoy vamos a ver el informe del mes"));
}

#[test]
fn voz_y_ruido() {
    for segundos in [1usize, 5, 30] {
        let n = 16000 * segundos;
        let mut semilla = 1234u64;
        let sala: Vec<f32> = (0..n)
            .map(|_| {
                semilla = semilla.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                ((semilla >> 48) as f32 - 32768.0) / 4_000_000.0
            })
            .collect();
        let teclas: Vec<f32> =
            sala.iter().enumerate().map(|(i, v)| if i % 3200 < 64 { v * 15.0 } else { *v }).collect();
        let aire: Vec<f32> =
            sala.iter().enumerate().map(|(i, v)| v * (i as f64 / 5000.0).sin().abs() as f32).collect();
        for (tipo, x) in [vec![0.0; n], sala, teclas, aire].iter().enumerate() {
            let a = analizar(x, None);
            let pico = probabilidades(x).iter().fold(0f32, |m, v| m.max(*v));
            assert!(a.muestras.is_empty(), "{segundos} s, tipo {tipo}, pico {pico}");
        }
    }
}

#[test]
fn voz_real_y_huecos() {
    let fuerte = voz_de(11);
    let baja: Vec<f32> = fuerte.iter().map(|v| v * 0.003).collect();
    let mas_silencio = [fuerte.clone(), vec![0.0; 640_000]].concat();
    assert!(analizar(&mas_silencio, None).segundos <= 12.5);
    assert!(analizar(&[fuerte.clone(), baja.clone()].concat(), None).muestras.len() > 19 * 16000);
    assert!(analizar(&baja, None).segundos > 3.0);
    assert!(!analizar(&[fuerte.clone(), vec![0.0; 80_000]].concat(), None).revisar);
}

#[test]
fn cortes() {
    let mut x = vec![0.004f32; 160_000];
    x[80_000] = 1.0;
    assert_eq!(audio::trozos(&x, 60, false).iter().map(Vec::len).sum::<usize>(), x.len());
    let larga = voz_de(900);
    let partes = audio::trozos(&larga, 113, true);
    assert_eq!(partes.len(), 8);
    assert_eq!(partes.iter().map(Vec::len).sum::<usize>(), larga.len());
}

#[test]
fn flac_correcto() {
    let datos = audio::flac(&voz()).unwrap();
    assert_eq!(&datos[..4], b"fLaC");
    assert!(datos.len() < voz().len() * 2);
}

struct Disco {
    dentro: Cursor<Vec<u8>>,
    escrituras: usize,
    falla_en: usize,
}
impl Write for Disco {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.escrituras += 1;
        if self.escrituras == self.falla_en {
            self.dentro.write_all(&b[..b.len() / 2])?;
            return Err(Error::other("lleno"));
        }
        self.dentro.write(b)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Seek for Disco {
    fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
        self.dentro.seek(p)
    }
}

#[test]
fn escritura_interrumpida() {
    let mut disco = Disco { dentro: Cursor::default(), escrituras: 0, falla_en: 4 };
    let mut cinta = Cinta::nueva(&mut disco);
    for i in 0..900 {
        cinta.anadir(&[i as f32; 1600]).unwrap();
    }
    drop(cinta);
    let x = audio::muestras(disco.dentro.get_ref());
    assert_eq!(x.len(), 900 * 1600);
    assert!((0..900).all(|i| x[i * 1600] == i as f32 && x[i * 1600 + 1599] == i as f32));
}
