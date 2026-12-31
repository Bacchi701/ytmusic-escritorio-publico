//! Lo que Tauri no ofrece y se pide directamente a WebView2.

use tauri::WebviewWindow;

#[cfg(windows)]
mod windows {
    use crate::reglas::REGLAS;
    use tauri::webview::PlatformWebview;
    use webview2_com::{
        take_pwstr, Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler,
    };
    use windows_core::{w, Interface, Result, HSTRING, PWSTR};
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
    };

    pub fn proceso(webview: &PlatformWebview) -> Result<u32> {
        let mut id = 0;
        // SAFETY: como en `bloquear`.
        unsafe {
            webview
                .controller()
                .CoreWebView2()?
                .BrowserProcessId(&mut id)?;
        }
        Ok(id)
    }

    pub fn esperar(proceso: u32) {
        const MAXIMO_MS: u32 = 10_000;
        // SAFETY: el identificador se comprueba antes de usarlo y se cierra una vez.
        unsafe {
            let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, proceso);
            if !p.is_null() {
                WaitForSingleObject(p, MAXIMO_MS);
                CloseHandle(p);
            }
        }
    }

    /// Responde 403 a las peticiones de publicidad, sin que salgan a la red.
    pub fn bloquear(webview: &PlatformWebview) -> Result<()> {
        let entorno = webview.environment();
        let manejador = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            // SAFETY: `args` es válido durante el evento; `Uri` entrega un texto
            // que `take_pwstr` copia y libera.
            unsafe {
                let mut uri = PWSTR::null();
                args.Request()?.Uri(&mut uri)?;
                if REGLAS.peticiones.es_anuncio(&take_pwstr(uri)) {
                    let respuesta = entorno.CreateWebResourceResponse(
                        None,
                        403,
                        w!("Bloqueado"),
                        w!("Access-Control-Allow-Origin: *"),
                    )?;
                    args.SetResponse(&respuesta)?;
                }
            }
            Ok(())
        }));
        // SAFETY: llamadas COM sobre un webview vivo, en el hilo que lo creó.
        unsafe {
            let nucleo = webview.controller().CoreWebView2()?;
            let mut token = 0;
            nucleo.add_WebResourceRequested(&manejador, &mut token)?;
            for filtro in REGLAS.peticiones.filtros() {
                nucleo
                    .cast::<ICoreWebView2_22>()?
                    .AddWebResourceRequestedFilterWithRequestSourceKinds(
                        &HSTRING::from(filtro),
                        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                    )?;
            }
        }
        Ok(())
    }

    /// Con la ventana fuera de la vista, WebView2 deja de dibujar la página y
    /// devuelve la memoria que puede. La música sigue.
    pub fn ahorrar_memoria(webview: &PlatformWebview, oculta: bool) -> Result<()> {
        let nivel = if oculta {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        let control = webview.controller();
        // SAFETY: como en `bloquear`.
        unsafe {
            control.SetIsVisible(!oculta)?;
            control
                .CoreWebView2()?
                .cast::<ICoreWebView2_19>()?
                .SetMemoryUsageTargetLevel(nivel)
        }
    }
}

#[cfg(windows)]
fn pedir<F>(ventana: &WebviewWindow, que: &'static str, f: F)
where
    F: FnOnce(&tauri::webview::PlatformWebview) -> windows_core::Result<()> + Send + 'static,
{
    let resultado = ventana.with_webview(move |w| {
        if let Err(e) = f(&w) {
            eprintln!("{que}: {e}");
        }
    });
    if let Err(e) = resultado {
        eprintln!("{que}: {e}");
    }
}

#[cfg(windows)]
pub fn bloquear_publicidad(ventana: &WebviewWindow) {
    pedir(
        ventana,
        "No se pudo bloquear la publicidad",
        windows::bloquear,
    );
}

#[cfg(windows)]
pub fn ahorrar_memoria(ventana: &WebviewWindow, oculta: bool) {
    pedir(ventana, "No se pudo cambiar el uso de memoria", move |w| {
        windows::ahorrar_memoria(w, oculta)
    });
}

/// Al reabrir la app, el proceso nuevo hereda esta variable del anterior.
#[cfg(windows)]
const NAVEGADOR_ANTERIOR: &str = "YTMUSIC_ESCRITORIO_NAVEGADOR_ANTERIOR";

/// Anota el navegador en uso, para esperarlo al volver a abrir la app.
#[cfg(windows)]
pub fn recordar_navegador(ventana: &WebviewWindow) {
    pedir(ventana, "No se pudo identificar el navegador", |w| {
        std::env::set_var(NAVEGADOR_ANTERIOR, windows::proceso(w)?.to_string());
        Ok(())
    });
}

/// WebView2 no admite otros argumentos mientras siga abierto el navegador
/// anterior, que comparte la misma carpeta de datos.
#[cfg(windows)]
pub fn esperar_navegador_anterior() {
    let anterior = std::env::var(NAVEGADOR_ANTERIOR);
    if let Some(proceso) = anterior.ok().and_then(|p| p.parse().ok()) {
        windows::esperar(proceso);
    }
    std::env::remove_var(NAVEGADOR_ANTERIOR);
}

// La app es solo para Windows; en Linux únicamente se ejecutan las pruebas.
#[cfg(not(windows))]
pub fn bloquear_publicidad(_: &WebviewWindow) {}
#[cfg(not(windows))]
pub fn ahorrar_memoria(_: &WebviewWindow, _: bool) {}
#[cfg(not(windows))]
pub fn recordar_navegador(_: &WebviewWindow) {}
#[cfg(not(windows))]
pub fn esperar_navegador_anterior() {}
