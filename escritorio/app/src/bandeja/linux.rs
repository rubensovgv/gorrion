use super::{Accion, Avisar, Icono, Linea, Peticion, hacer, menu};
use crate::{orden::Modelo, plataforma::linux::entorno};
use ksni::{
    MenuItem, ToolTip,
    blocking::{Handle, TrayMethods},
    menu::{CheckmarkItem, StandardItem, SubMenu},
};
use std::sync::Arc;

struct Pajaro {
    modelo: Arc<dyn Modelo>,
    avisar: Avisar,
    icono: Icono,
    simbolico: bool,
}

impl Pajaro {
    fn cuelga(&self, l: Linea) -> MenuItem<Self> {
        let limpio = |s: String| s.replace('_', "__");
        match l {
            Linea::Raya => MenuItem::Separator,
            Linea::Sub(texto, v) => SubMenu {
                label: limpio(texto),
                enabled: !v.is_empty(),
                submenu: v.into_iter().map(|l| self.cuelga(l)).collect(),
                ..Default::default()
            }
            .into(),
            Linea::Boton { texto, activo, marcado: Some(si), accion, .. } => CheckmarkItem {
                label: limpio(texto),
                enabled: activo,
                checked: si,
                activate: Box::new(move |p: &mut Self| p.haz(accion)),
                ..Default::default()
            }
            .into(),
            Linea::Boton { texto, atajo, activo, accion, .. } => StandardItem {
                label: limpio(if atajo.is_empty() { texto } else { format!("{texto}  ({atajo})") }),
                enabled: activo,
                activate: Box::new(move |p: &mut Self| p.haz(accion)),
                ..Default::default()
            }
            .into(),
        }
    }

    fn haz(&self, a: Accion) {
        if let Some(f) = ksni::current_xdg_activation_token() {
            *super::FICHA.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
        }
        hacer(&*self.modelo, &self.avisar, a);
    }
}

impl ksni::Tray for Pajaro {
    fn id(&self) -> String {
        "app.gorrion.Gorrion".into()
    }

    fn title(&self) -> String {
        "Gorrión".into()
    }

    fn icon_name(&self) -> String {
        if self.simbolico && !self.icono.graba { "app.gorrion.Gorrion-symbolic".into() } else { String::new() }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        [22, 44]
            .into_iter()
            .map(|lado| ksni::Icon {
                width: lado,
                height: lado,
                data: self.icono.puntos(lado as u32, [242; 3]).into_iter().flat_map(|[r, g, b, a]| [a, r, g, b]).collect(),
            })
            .collect()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip { title: self.icono.rotulo().into(), ..Default::default() }
    }

    fn activate(&mut self, _: i32, _: i32) {
        self.haz(Accion::Pide(Peticion::Abrir(None)));
    }

    fn menu_about_to_show(&mut self) {}

    fn menu(&self) -> Vec<MenuItem<Self>> {
        menu(&self.modelo.estado()).into_iter().map(|l| self.cuelga(l)).collect()
    }
}

pub struct Bandeja(Handle<Pajaro>);

impl Bandeja {
    pub fn abrir(modelo: Arc<dyn Modelo>, avisar: Avisar) -> Option<Self> {
        let icono = Icono::de(&modelo.estado());
        Pajaro { modelo, avisar, icono, simbolico: entorno::hay_simbolico() }.spawn().ok().map(Self)
    }

    pub fn pintar(&self, icono: Icono) {
        self.0.update(|p| p.icono = icono);
    }

    pub fn cerrar(&self) {
        self.0.shutdown().wait();
    }
}
