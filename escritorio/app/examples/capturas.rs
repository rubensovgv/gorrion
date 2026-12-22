use gorrion_app::capturas;
use gorrion_nucleo::idioma::InterfaceLanguage;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let hay = |s: &str| a.iter().any(|x| x == s);
    let idioma = if hay("--ingles") { InterfaceLanguage::En } else { InterfaceLanguage::Es };
    capturas::hacer(std::path::Path::new(&a[1]), idioma, hay("--vuelo"), hay("--bienvenida"));
}
