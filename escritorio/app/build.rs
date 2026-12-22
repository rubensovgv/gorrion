fn main() {
    println!("cargo:rerun-if-changed=../empaquetado/gorrion.rc");
    println!("cargo:rerun-if-changed=../empaquetado/gorrion.ico");
    println!("cargo:rerun-if-changed=../empaquetado/gorrion.manifest");
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("windows") => {
            embed_resource::compile_for("../empaquetado/gorrion.rc", ["gorrion"], embed_resource::NONE).manifest_required().unwrap();
        }
        // CRÍTICO: DT_RPATH y no RUNPATH: así las bibliotecas que trae la AppImage encuentran también a las suyas.
        Ok("linux") => println!("cargo:rustc-link-arg-bins=-Wl,--disable-new-dtags,-rpath,$ORIGIN/../lib/gorrion"),
        _ => {}
    }
}
