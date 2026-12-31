//! Decide qué direcciones se abren dentro de la app.

use tauri::Url;

/// YouTube y las páginas por las que pasa el inicio de sesión de Google.
/// Se comparan completas: un subdominio que no esté aquí no entra.
const PERMITIDOS: &[&str] = &[
    "music.youtube.com",
    "www.youtube.com",
    "accounts.youtube.com",
    "consent.youtube.com",
    "accounts.google.com",
    "accounts.google.cl",
    "consent.google.com",
    "gds.google.com",
];

pub fn permitida(url: &Url) -> bool {
    if url.as_str() == "about:blank" {
        return true;
    }
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|h| PERMITIDOS.contains(&h))
}

/// Lo demás va al navegador del sistema, pero solo si es una página web: así
/// un enlace no puede abrir archivos ni otros programas.
pub fn para_el_navegador(url: &Url) -> bool {
    matches!(url.scheme(), "https" | "http")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn url(s: &str) -> Url {
        s.parse().unwrap()
    }

    #[test]
    fn permite_youtube_y_el_inicio_de_sesion() {
        for u in [
            "https://music.youtube.com/watch?v=x",
            "https://accounts.google.com/ServiceLogin",
            "https://accounts.google.cl/accounts/SetSID",
            "https://accounts.youtube.com/accounts/SetSID",
            "about:blank",
        ] {
            assert!(permitida(&url(u)), "{u}");
        }
    }

    #[test]
    fn rechaza_lo_demas() {
        for u in [
            "http://music.youtube.com/",
            "https://music.youtube.com.malo.com/",
            "https://malo.com/?u=music.youtube.com",
            "https://music.youtube.com@malo.com/",
            "https://music.youtube.com:8443/",
            "https://google.com/",
            "file:///C:/Windows/system32/calc.exe",
            "javascript:alert(1)",
            "about:config",
        ] {
            assert!(!permitida(&url(u)), "{u}");
        }
    }

    #[test]
    fn solo_entrega_paginas_web_al_navegador() {
        assert!(para_el_navegador(&url("https://malo.com/")));
        for u in [
            "file:///C:/a.exe",
            "ms-settings:display",
            "javascript:alert(1)",
        ] {
            assert!(!para_el_navegador(&url(u)), "{u}");
        }
    }
}
