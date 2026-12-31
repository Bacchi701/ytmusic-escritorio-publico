//! El icono junto al reloj: controla la música y mantiene la app abierta al
//! cerrar la ventana.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::{
    ajustes::{self, Ajustes},
    reglas::REGLAS,
    webview2, VENTANA,
};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Manager, WebviewWindow,
};

pub fn crear(app: &App, ajustes: &Ajustes) -> tauri::Result<()> {
    let opcion = |id: &str, texto: &str| MenuItem::with_id(app, id, texto, true, None::<&str>);
    let casilla = |id: &str, texto: &str, marcada: bool| {
        CheckMenuItem::with_id(app, id, texto, true, marcada, None::<&str>)
    };
    let menu = Menu::with_items(
        app,
        &[
            &opcion("abrir", "Abrir")?,
            &PredefinedMenuItem::separator(app)?,
            &opcion("reproducir", "Reproducir / Pausar")?,
            &opcion("siguiente", "Siguiente")?,
            &opcion("anterior", "Anterior")?,
            &PredefinedMenuItem::separator(app)?,
            &casilla("bloquear", "Bloquear anuncios", ajustes.bloquear_anuncios)?,
            &casilla(
                "sin_aceleracion",
                "Ahorrar memoria (sin aceleración gráfica)",
                ajustes.sin_aceleracion,
            )?,
            &PredefinedMenuItem::separator(app)?,
            &opcion("salir", "Salir")?,
        ],
    )?;
    let mut icono = TrayIconBuilder::new()
        .tooltip("YT Music Escritorio")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, evento| match evento.id().as_ref() {
            "abrir" => mostrar(app),
            "reproducir" => pulsar(app, &REGLAS.controles.reproducir),
            "siguiente" => pulsar(app, &REGLAS.controles.siguiente),
            "anterior" => pulsar(app, &REGLAS.controles.anterior),
            "bloquear" => cambiar(app, |a| a.bloquear_anuncios = !a.bloquear_anuncios),
            "sin_aceleracion" => cambiar(app, |a| a.sin_aceleracion = !a.sin_aceleracion),
            "salir" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|icono, evento| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = evento
            {
                mostrar(icono.app_handle());
            }
        });
    if let Some(imagen) = app.default_window_icon() {
        icono = icono.icon(imagen.clone());
    }
    icono.build(app)?;
    Ok(())
}

/// Guarda el cambio y vuelve a abrir la app, porque ambas opciones se aplican
/// al crear la ventana. Si no se pudo guardar, el menú vuelve a mostrar lo que
/// sigue vigente.
fn cambiar(app: &AppHandle, cambio: impl FnOnce(&mut Ajustes)) {
    let guardado = ajustes::ruta(app).and_then(|ruta| {
        let mut ajustes = Ajustes::leer(&ruta);
        cambio(&mut ajustes);
        Ok(ajustes.guardar(&ruta)?)
    });
    if let Err(e) = guardado {
        eprintln!("No se pudo guardar el ajuste: {e}");
    }
    if let Some(ventana) = app.get_webview_window(VENTANA) {
        webview2::recordar_navegador(&ventana);
    }
    app.request_restart();
}

pub fn mostrar(app: &AppHandle) {
    let Some(ventana) = app.get_webview_window(VENTANA) else {
        return;
    };
    let resultado = ventana
        .show()
        .and_then(|()| ventana.unminimize())
        .and_then(|()| ventana.set_focus());
    if let Err(e) = resultado {
        eprintln!("No se pudo mostrar la ventana: {e}");
    }
    ajustar_memoria(&ventana);
}

/// Devuelve si la ventana quedó oculta.
pub fn ocultar(ventana: &WebviewWindow) -> bool {
    if let Err(e) = ventana.hide() {
        eprintln!("No se pudo ocultar la ventana: {e}");
        return false;
    }
    ajustar_memoria(ventana);
    true
}

/// Ahorra memoria mientras la ventana está oculta o minimizada.
pub fn ajustar_memoria(ventana: &WebviewWindow) {
    static AHORRANDO: AtomicBool = AtomicBool::new(false);
    // Si Windows no responde, se supone que la ventana está a la vista: así
    // nunca queda en blanco.
    let a_la_vista =
        ventana.is_visible().unwrap_or(true) && !ventana.is_minimized().unwrap_or(false);
    if AHORRANDO.swap(!a_la_vista, Ordering::Relaxed) == a_la_vista {
        webview2::ahorrar_memoria(ventana, !a_la_vista);
    }
}

/// Pulsa un botón del reproductor de la página.
fn pulsar(app: &AppHandle, selector: &str) {
    let Some(ventana) = app.get_webview_window(VENTANA) else {
        return;
    };
    if let Err(e) = ventana.eval(script_pulsar(selector)) {
        eprintln!("No se pudo controlar el reproductor: {e}");
    }
}

fn script_pulsar(selector: &str) -> String {
    format!(
        "if (location.hostname === 'music.youtube.com') document.querySelector({})?.click();",
        serde_json::Value::from(selector)
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_selector_va_como_texto() {
        assert!(script_pulsar(r#"a["b"]"#).contains(r#"querySelector("a[\"b\"]")?.click()"#));
    }
}
