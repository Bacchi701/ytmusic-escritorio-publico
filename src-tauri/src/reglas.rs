//! Lo que identifica un anuncio y los botones del reproductor, leído de
//! `inyeccion/reglas.json`.

use serde::Deserialize;
use std::sync::LazyLock;
use tauri::Url;

pub const TEXTO: &str = include_str!("../../inyeccion/reglas.json");

pub static REGLAS: LazyLock<Reglas> =
    LazyLock::new(|| serde_json::from_str(TEXTO).expect("reglas.json no es válido"));

#[derive(Deserialize)]
pub struct Reglas {
    pub peticiones: Peticiones,
    pub controles: Controles,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peticiones {
    pub dominios: Vec<String>,
    pub rutas_de_youtube: Vec<String>,
}

#[derive(Deserialize)]
pub struct Controles {
    pub reproducir: String,
    pub siguiente: String,
    pub anterior: String,
}

impl Peticiones {
    /// Si la dirección es de un servidor que solo sirve publicidad, o de una
    /// ruta de YouTube dedicada a ella.
    pub fn es_anuncio(&self, direccion: &str) -> bool {
        let Ok(url) = direccion.parse::<Url>() else {
            return false;
        };
        let Some(host) = url.host_str() else {
            return false;
        };
        let pertenece = |dominio: &str| {
            host.strip_suffix(dominio)
                .is_some_and(|resto| resto.is_empty() || resto.ends_with('.'))
        };
        self.dominios.iter().any(|d| pertenece(d))
            || (pertenece("youtube.com")
                && self
                    .rutas_de_youtube
                    .iter()
                    .any(|r| url.path().starts_with(r.as_str())))
    }

    /// Filtros para WebView2. Son aproximados, porque `*` abarca cualquier
    /// texto: quien decide es `es_anuncio`.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn filtros(&self) -> Vec<String> {
        let dominios = self.dominios.iter().map(|d| format!("*{d}/*"));
        let rutas = self
            .rutas_de_youtube
            .iter()
            .map(|r| format!("*youtube.com{r}*"));
        dominios.chain(rutas).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_la_publicidad() {
        for u in [
            "https://googleads.g.doubleclick.net/pagead/id",
            "https://doubleclick.net/x",
            "https://pagead2.googlesyndication.com/pagead/js/a.js",
            "https://music.youtube.com/pagead/interaction/",
            "https://www.youtube.com/api/stats/ads?x=1",
        ] {
            assert!(REGLAS.peticiones.es_anuncio(u), "{u}");
        }
    }

    #[test]
    fn deja_pasar_la_musica_y_la_sesion() {
        for u in [
            "https://music.youtube.com/youtubei/v1/player",
            "https://rr1---sn-x.googlevideo.com/videoplayback?ctier=L",
            "https://music.youtube.com/api/stats/playback?x=/pagead/",
            "https://accounts.google.com/ServiceLogin?continue=https://doubleclick.net/",
            "https://nodoubleclick.net/",
            "https://malo.com/pagead/",
            "no es una dirección",
        ] {
            assert!(!REGLAS.peticiones.es_anuncio(u), "{u}");
        }
    }
}
