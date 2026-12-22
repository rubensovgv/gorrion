use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=GORRION_MOTOR");
    println!("cargo:rerun-if-changed=puente.c");
    let raiz = env::var_os("GORRION_MOTOR").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../target/motor")
    });
    if !raiz.join("include/parakeet.h").exists() {
        panic!("Falta el motor en {}. Ejecuta escritorio/scripts/motor.sh", raiz.display());
    }
    cc::Build::new().file("puente.c").include(raiz.join("include")).std("c11").compile("puente");
    println!("cargo:rustc-link-search=native={}", raiz.join("lib").display());
    for nombre in ["whisper", "parakeet", "ggml", "ggml-base"] {
        println!("cargo:rustc-link-lib=dylib={nombre}");
    }
}
