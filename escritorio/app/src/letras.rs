use egui::{
    Context, FontData,
    epaint::text::{FallbackRequest, FontInsert, FontPriority, InsertFontFamily},
};
use std::{path::PathBuf, sync::Arc};

/// ARQUITECTURA: Geist solo tiene alfabeto latino y cirílico. Lo demás se busca entre las fuentes del sistema, y solo si aparece.
pub fn respaldo(ctx: &Context) {
    ctx.add_font_provider(Arc::new(|p: &FallbackRequest<'_>| {
        let letra = p.cluster.chars().next()?;
        let (archivo, indice) = buscar(letra)?;
        let mut datos = FontData::from_owned(std::fs::read(&archivo).ok()?);
        datos.index = indice;
        let nombre = format!("{}#{indice}", archivo.display());
        Some(FontInsert::new(&nombre, datos, vec![InsertFontFamily { family: p.family.clone(), priority: FontPriority::Lowest }]))
    }));
}

#[cfg(target_os = "linux")]
fn buscar(letra: char) -> Option<(PathBuf, u32)> {
    let patron = format!(":charset={:x}:color=false:scalable=true", letra as u32);
    let r = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", &patron]).output().ok()?;
    let texto = String::from_utf8(r.stdout).ok()?;
    let (archivo, indice) = texto.split_once('\n')?;
    Some((archivo.into(), indice.trim().parse::<u32>().unwrap_or(0) & 0xFFFF))
}

#[cfg(windows)]
fn buscar(letra: char) -> Option<(PathBuf, u32)> {
    let nombres: &[&str] = match letra as u32 {
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF => &["segoeui.ttf", "arial.ttf"],
        0x0900..=0x0DFF => &["Nirmala.ttc", "Nirmala.ttf"],
        0x0E00..=0x0EFF | 0x1780..=0x17FF => &["LeelawUI.ttf"],
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => &["YuGothM.ttc", "msgothic.ttc"],
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => &["malgun.ttf"],
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFF65 | 0x20000..=0x3FFFF => &["msyh.ttc", "simsun.ttc"],
        0x2190..=0x2BFF | 0x1F000..=0x1FAFF => &["seguisym.ttf", "seguiemj.ttf"],
        _ => &["segoeui.ttf"],
    };
    let raiz = PathBuf::from(std::env::var_os("SystemRoot")?).join("Fonts");
    nombres.iter().map(|n| raiz.join(n)).find(|r| r.exists()).map(|r| (r, 0))
}

#[cfg(target_os = "macos")]
fn buscar(_: char) -> Option<(PathBuf, u32)> {
    Some(("/System/Library/Fonts/Supplemental/Arial Unicode.ttf".into(), 0))
}
