// Sin ventana de consola en la versión final.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ajustes;
mod bandeja;
mod navegacion;
mod reglas;
mod webview2;

use ajustes::Ajustes;
use tauri::{
    webview::NewWindowResponse, AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder,
    WindowEvent,
};
use tauri_plugin_opener::OpenerExt;

const VENTANA: &str = "principal";
const INICIO: &str = "https://music.youtube.com";
const BLOQUEADOR: &str = include_str!("../../inyeccion/bloqueador.js");

fn script_bloqueador() -> String {
    BLOQUEADOR.replace("__REGLAS__", reglas::TEXTO)
}

fn abrir_fuera(app: &AppHandle, url: &Url) {
    if navegacion::para_el_navegador(url) {
        if let Err(e) = app.opener().open_url(url.as_str(), None::<&str>) {
            eprintln!("No se pudo abrir el enlace en el navegador: {e}");
        }
    }
}

fn main() {
    tauri::Builder::default()
        // Tiene que ser el primero: si la app ya está abierta, muestra esa
        // ventana y termina aquí.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            bandeja::mostrar(app)
        }))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            webview2::esperar_navegador_anterior();
            let ajustes = Ajustes::leer(&ajustes::ruta(app.handle())?);
            let para_navegar = app.handle().clone();
            let para_ventanas = app.handle().clone();
            let mut ventana =
                WebviewWindowBuilder::new(app, VENTANA, WebviewUrl::External(INICIO.parse()?))
                    .title("YT Music Escritorio")
                    .inner_size(1280.0, 800.0)
                    .min_inner_size(480.0, 360.0)
                    .additional_browser_args(&ajustes.argumentos())
                    .on_navigation(move |url| {
                        let dentro = navegacion::permitida(url);
                        if !dentro {
                            abrir_fuera(&para_navegar, url);
                        }
                        dentro
                    })
                    // YouTube Music no necesita descargar archivos al PC.
                    .on_download(|_, _| false)
                    .on_new_window(move |url, _| {
                        abrir_fuera(&para_ventanas, &url);
                        NewWindowResponse::Deny
                    });
            if ajustes.bloquear_anuncios {
                ventana = ventana.initialization_script(script_bloqueador());
            }
            let ventana = ventana.build()?;
            if ajustes.bloquear_anuncios {
                webview2::bloquear_publicidad(&ventana);
            }
            bandeja::crear(app, &ajustes)?;
            Ok(())
        })
        .on_window_event(|ventana, evento| {
            let Some(ventana) = ventana.app_handle().get_webview_window(VENTANA) else {
                return;
            };
            match evento {
                WindowEvent::CloseRequested { api, .. } if bandeja::ocultar(&ventana) => {
                    api.prevent_close();
                }
                // Minimizar y restaurar llegan como un cambio de tamaño.
                WindowEvent::Resized(_) | WindowEvent::Focused(true) => {
                    bandeja::ajustar_memoria(&ventana);
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la aplicación");
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_script_lleva_las_reglas() {
        let s = script_bloqueador();
        assert!(!s.contains("__REGLAS__"));
        assert!(s.contains("\"adPlacements\""));
    }
}
