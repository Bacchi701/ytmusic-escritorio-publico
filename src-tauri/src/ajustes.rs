//! Las opciones del menú del icono, guardadas entre sesiones.

use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};

/// Los que Tauri usa por su cuenta y que hay que repetir al indicar otros.
const ARGUMENTOS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
     --autoplay-policy=no-user-gesture-required";

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub bloquear_anuncios: bool,
    /// Dibuja la página sin la tarjeta gráfica: menos memoria, más procesador.
    pub sin_aceleracion: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            bloquear_anuncios: true,
            sin_aceleracion: false,
        }
    }
}

impl Ajustes {
    /// Si el archivo falta o está dañado, usa los valores iniciales.
    pub fn leer(ruta: &Path) -> Self {
        fs::read(ruta)
            .ok()
            .and_then(|datos| serde_json::from_slice(&datos).ok())
            .unwrap_or_default()
    }

    pub fn guardar(&self, ruta: &Path) -> io::Result<()> {
        if let Some(carpeta) = ruta.parent() {
            fs::create_dir_all(carpeta)?;
        }
        fs::write(ruta, serde_json::to_vec(self)?)
    }

    /// Argumentos con los que se abre WebView2.
    pub fn argumentos(&self) -> String {
        let extra = if self.sin_aceleracion {
            " --disable-gpu"
        } else {
            ""
        };
        format!("{ARGUMENTOS}{extra}")
    }
}

pub fn ruta(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("ajustes.json"))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::{fs, path::PathBuf};

    fn carpeta(nombre: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("ytm-{}-{nombre}", std::process::id()));
        let _ = fs::remove_dir_all(&c);
        c
    }

    const INICIALES: Ajustes = Ajustes {
        bloquear_anuncios: true,
        sin_aceleracion: false,
    };

    #[test]
    fn sin_archivo_el_bloqueador_esta_encendido() {
        assert_eq!(
            Ajustes::leer(&carpeta("nada").join("ajustes.json")),
            INICIALES
        );
    }

    #[test]
    fn un_archivo_danado_no_impide_abrir_la_app() {
        let c = carpeta("danado");
        fs::create_dir_all(&c).unwrap();
        let ruta = c.join("ajustes.json");
        fs::write(&ruta, "{\"bloquear").unwrap();
        assert_eq!(Ajustes::leer(&ruta), INICIALES);
        fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn lo_guardado_se_recupera() {
        let c = carpeta("guardado");
        let ruta = c.join("ajustes.json");
        let a = Ajustes {
            bloquear_anuncios: false,
            sin_aceleracion: true,
        };
        a.guardar(&ruta).unwrap();
        assert_eq!(Ajustes::leer(&ruta), a);
        fs::remove_dir_all(c).unwrap();
    }

    #[test]
    fn la_aceleracion_solo_se_apaga_si_se_pide() {
        let sin = Ajustes {
            sin_aceleracion: true,
            ..INICIALES
        };
        assert!(!INICIALES.argumentos().contains("--disable-gpu"));
        assert!(sin.argumentos().contains("--disable-gpu"));
        // Los que Tauri pondría por su cuenta y se pierden al indicar otros.
        for a in [INICIALES, sin] {
            assert!(a.argumentos().contains("msSmartScreenProtection"));
            assert!(a
                .argumentos()
                .contains("--autoplay-policy=no-user-gesture-required"));
        }
    }
}
