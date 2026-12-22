mod comun;
use comun::{cierto, pausa};
use gorrion_nucleo::{
    contrato::BackgroundAudio::{Keep, Lower, Mute},
    fallo::Res,
    fondo::{BAJADO, Fondo},
    plataforma::{Altavoz, Salida},
};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

struct Dentro {
    salidas: Vec<Salida>,
    niveles: Vec<f32>,
    lecturas: usize,
}
struct Falso(Mutex<Dentro>);

fn salida(uid: &str, volumen: f32) -> Salida {
    Salida { uid: uid.into(), volumen, silencio: false, suena: true, auriculares: false }
}

impl Falso {
    fn nuevo() -> Arc<Self> {
        Arc::new(Self(Mutex::new(Dentro { salidas: vec![salida("a", 0.375)], niveles: vec![], lecturas: 0 })))
    }
    fn ver(&self, i: usize) -> Salida {
        self.0.lock().unwrap().salidas[i].clone()
    }
    fn cambiar(&self, f: impl FnOnce(&mut Salida)) {
        f(&mut self.0.lock().unwrap().salidas[0]);
    }
}

impl Altavoz for Falso {
    fn leer(&self, uid: Option<&str>) -> Option<Salida> {
        let mut d = self.0.lock().unwrap();
        d.lecturas += 1;
        d.salidas.iter().find(|s| uid.is_none_or(|u| u == s.uid)).cloned()
    }
    fn volumen(&self, uid: &str, v: f32) -> bool {
        let mut d = self.0.lock().unwrap();
        d.niveles.push(v);
        d.salidas.iter_mut().find(|s| s.uid == uid).map(|s| s.volumen = v).is_some()
    }
    fn silencio(&self, uid: &str, v: bool) -> bool {
        self.0.lock().unwrap().salidas.iter_mut().find(|s| s.uid == uid).map(|s| s.silencio = v).is_some()
    }
    fn sonar(&self, _: &[f32], _: usize, _: f32, _: &mut dyn FnMut(usize) -> bool) -> Res<()> {
        Ok(())
    }
}

fn casi(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.0001
}

#[test]
fn baja_y_vuelve() {
    let raiz = tempfile::tempdir().unwrap();
    let a = Falso::nuevo();
    let f = Fondo::nuevo(raiz.path(), a.clone());
    for modo in [Lower, Mute] {
        let id = Uuid::new_v4();
        f.empezar(id, modo);
        let meta = if modo == Mute { 0.0 } else { 0.375 * BAJADO };
        assert!(cierto(2.0, || casi(a.ver(0).volumen, meta) && a.ver(0).silencio == (modo == Mute)));
        assert!(raiz.path().join("output.json").exists());
        f.terminar(id);
        f.esperar_vuelta();
        assert!(cierto(2.0, || casi(a.ver(0).volumen, 0.375) && !a.ver(0).silencio));
        assert!(cierto(1.0, || !raiz.path().join("output.json").exists()));
    }
}

#[test]
fn manda_el_usuario() {
    let raiz = tempfile::tempdir().unwrap();
    let a = Falso::nuevo();
    let f = Fondo::nuevo(raiz.path(), a.clone());
    let id = Uuid::new_v4();
    f.empezar(id, Lower);
    assert!(cierto(2.0, || casi(a.ver(0).volumen, 0.375 * BAJADO)));
    pausa(50);
    a.cambiar(|s| s.volumen = 0.7);
    f.terminar(id);
    f.esperar_vuelta();
    pausa(100);
    assert!(a.ver(0).volumen == 0.7 && !raiz.path().join("output.json").exists());
}

#[test]
fn cambia_de_salida() {
    let raiz = tempfile::tempdir().unwrap();
    let a = Falso::nuevo();
    let f = Fondo::nuevo(raiz.path(), a.clone());
    let id = Uuid::new_v4();
    f.empezar(id, Lower);
    assert!(cierto(2.0, || casi(a.ver(0).volumen, 0.375 * BAJADO)));
    pausa(50);
    a.0.lock().unwrap().salidas.insert(0, salida("b", 0.8));
    assert!(cierto(2.0, || casi(a.ver(0).volumen, 0.8 * BAJADO) && casi(a.ver(1).volumen, 0.375)));
    f.terminar(id);
    assert!(cierto(2.0, || casi(a.ver(0).volumen, 0.8)));
}

#[test]
fn no_toca_lo_que_no_debe() {
    let raiz = tempfile::tempdir().unwrap();
    let a = Falso::nuevo();
    let f = Fondo::nuevo(raiz.path(), a.clone());
    f.empezar(Uuid::new_v4(), Keep);
    pausa(60);
    assert_eq!(a.0.lock().unwrap().lecturas, 0);
    a.cambiar(|s| s.silencio = true);
    f.empezar(Uuid::new_v4(), Mute);
    pausa(60);
    assert!(a.ver(0).silencio && a.0.lock().unwrap().niveles.is_empty());
    a.cambiar(|s| (s.silencio, s.volumen) = (false, 0.0));
    f.empezar(Uuid::new_v4(), Mute);
    pausa(60);
    assert!(!a.ver(0).silencio && a.0.lock().unwrap().niveles.is_empty());
}

#[test]
fn se_recupera_tras_morir() {
    for usuario in [false, true] {
        let raiz = tempfile::tempdir().unwrap();
        let a = Falso::nuevo();
        a.cambiar(|s| (s.volumen, s.silencio) = (if usuario { 0.8 } else { 0.0 }, !usuario));
        std::fs::write(
            raiz.path().join("output.json"),
            r#"{"a":{"original":0.375,"esperado":0.0,"suelo":0.0,"silencio":true}}"#,
        )
        .unwrap();
        let f = Fondo::nuevo(raiz.path(), a.clone());
        f.cerrar();
        assert!(casi(a.ver(0).volumen, if usuario { 0.8 } else { 0.375 }) && !a.ver(0).silencio);
        assert!(!raiz.path().join("output.json").exists());
    }
}
