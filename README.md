# YT Music Escritorio

App de escritorio para Windows que muestra el YouTube Music oficial, sin anuncios. Uso personal.

## Cómo está hecho

- `src-tauri/`: la ventana (Tauri 2 + WebView2), la lista de direcciones permitidas, el bloqueo de peticiones y la bandeja.
- `inyeccion/bloqueador.js`: quita los anuncios dentro de la página.
- `inyeccion/reglas.json`: qué campos, servidores y botones identifican un anuncio. Si vuelven los anuncios, se empieza por aquí.
- `pruebas/`: pruebas del bloqueador (`npm test`).

GitHub Actions compila el instalador en cada pull request, así que no hace falta instalar Rust en el PC. Se descarga desde la ejecución, en **Artifacts** > `instalador-windows`.

El método de bloqueo se inspira en [ytmusic-desktop](https://github.com/Ariazonaa/ytmusic-desktop) (licencia MIT, © 2026 Ariazonaa).

## Opciones del menú del icono

- **Bloquear anuncios**: encendida al instalar. Conviene apagarla con una cuenta Premium, que ya no trae anuncios: así la página carga sin ninguna modificación.
- **Ahorrar memoria (sin aceleración gráfica)**: apagada al instalar. Dibuja la página con el procesador en vez de la tarjeta gráfica. Los videos usan más procesador.

Al cambiar una, la app se cierra y se vuelve a abrir sola. Se guardan en `%APPDATA%\io.github.bacchi701.ytmusic-escritorio\ajustes.json`.

## Si vuelven los anuncios

YouTube cambia de vez en cuando. Lo primero es editar `inyeccion/reglas.json`:

| Regla | Qué contiene |
| --- | --- |
| `camposDeAnuncios` | Partes de la respuesta de YouTube que indican qué anuncios poner |
| `peticiones` | Servidores y rutas que solo sirven publicidad |
| `reproductorConAnuncio`, `botonesOmitir` | Cómo se reconoce y se omite un anuncio que ya empezó |
| `controles` | Botones que pulsa el menú del icono |

Después se abre un pull request, GitHub compila el instalador y se instala encima del anterior. Si no basta con las reglas, YouTube cambió el mecanismo y hay que revisar `inyeccion/bloqueador.js`.

## Seguridad

- La página no puede usar funciones de Windows: no hay ninguna orden de Tauri habilitada.
- Solo se abren dentro de la app YouTube y el inicio de sesión de Google (`src-tauri/src/navegacion.rs`). Las descargas están desactivadas.
- La sesión se guarda en el perfil de WebView2 del usuario de Windows. La app no lee la contraseña ni las cookies.
- Las dependencias se revisan con `cargo audit` y `npm audit` antes de cada versión.
