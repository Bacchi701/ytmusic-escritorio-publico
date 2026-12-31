// Abre la app compilada en Windows y comprueba, dentro de la página real de
// YouTube Music, que el bloqueador está activo. Uso: node humo-windows.mjs app.exe
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { setMaxListeners } from "node:events";
import { setTimeout as esperar } from "node:timers/promises";

const PUERTO = 9333;
const app = spawn(process.argv[2], { stdio: "inherit" });

const pwsh = (script) =>
  execFileSync("pwsh", ["-NoProfile", "-Command", script], { encoding: "utf8" }).trim();

const memoria = () => pwsh(`
  $p = Get-Process msedgewebview2, ytmusic-escritorio -ErrorAction SilentlyContinue
  '{0:N0} MB en uso' -f (($p | Measure-Object WorkingSet64 -Sum).Sum / 1MB)`);

// Muestra qué estaba pasando en Windows cuando la comprobación falla.
function diagnosticar() {
  const ps = `
    Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe' or Name='ytmusic-escritorio.exe'" |
      ForEach-Object { $_.CommandLine }
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $i.Save("$PWD\\captura-escritorio.png")`;
  try {
    console.log(pwsh(ps));
  } catch (e) {
    console.log("No se pudo diagnosticar:", e.message);
  }
}

async function buscarPagina({ reabierta = false } = {}) {
  let visto = "el puerto de depuración no responde";
  for (let i = 0; i < 45; i++) {
    if (!reabierta) assert.equal(app.exitCode, null, "la app se cerró sola");
    try {
      const paginas = await (await fetch(`http://127.0.0.1:${PUERTO}/json`)).json();
      visto = JSON.stringify(paginas.map((p) => [p.type, p.url]));
      const pagina = paginas.find((p) => p.type === "page" && p.url.startsWith("https://"));
      if (pagina) return pagina;
    } catch {} // El puerto aún no responde.
    await esperar(1000);
  }
  throw new Error(`la ventana no cargó ninguna página en 45 s: ${visto}`);
}

async function conectar(opciones) {
  const pagina = await buscarPagina(opciones);
  await esperar(8000);
  const ws = new WebSocket(pagina.webSocketDebuggerUrl);
  await new Promise((ok, mal) => { ws.onopen = ok; ws.onerror = mal; });
  setMaxListeners(0, ws);
  let id = 0;
  const pedir = (method, params = {}) => new Promise((ok) => {
    const n = ++id;
    ws.addEventListener("message", (m) => {
      const r = JSON.parse(m.data);
      if (r.id === n) ok(r.result);
    });
    ws.send(JSON.stringify({ id: n, method, params }));
  });
  const evaluar = async (expression) =>
    (await pedir("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result.value;
  const estado = (u) => evaluar(`fetch(${JSON.stringify(u)}).then((r) => r.status, (e) => String(e))`);
  return { ws, pedir, evaluar, estado };
}

const LIMPIAR = `JSON.stringify(JSON.parse('{"adPlacements":[1],"a":1}'))`;
const ANUNCIO = "https://music.youtube.com/pagead/prueba";

const procesoApp = () => pwsh("(Get-Process ytmusic-escritorio -ErrorAction SilentlyContinue).Id -join ','");
const argumentosNavegador = () => pwsh(`
  (Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
    Where-Object { $_.CommandLine -notmatch '--type=' }).CommandLine -join "\n"`);

// Pulsa una opción del menú del icono y espera a que la app se vuelva a abrir.
// Windows avisa del clic con WM_COMMAND y el número de la opción: la biblioteca
// de menús los reparte desde 1000, en el orden en que bandeja.rs las crea.
const OPCIONES = { bloquear: 1006, sinAceleracion: 1007 };
async function cambiarOpcion(opcion) {
  const antes = procesoApp();
  console.log("Opción", opcion, "| aviso entregado:", pwsh(`
    $t = Add-Type -PassThru -Name M -Namespace W -MemberDefinition @'
      [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t);
      [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
'@
    $t::PostMessage($t::FindWindow('tray_icon_app', [IntPtr]::Zero), 0x111, [IntPtr]${OPCIONES[opcion]}, [IntPtr]::Zero)`));
  for (let i = 0; i < 20; i++) {
    const ahora = procesoApp();
    if (/^\d+$/.test(ahora) && ahora !== antes) return conectar({ reabierta: true });
    await esperar(1000);
  }
  throw new Error(`la app no se volvió a abrir: antes ${antes}, ahora ${procesoApp()}`);
}

try {
  const { ws, pedir, evaluar, estado } = await conectar();

  const captura = await pedir("Page.captureScreenshot", { format: "png" });
  writeFileSync("captura.png", Buffer.from(captura.data, "base64"));

  const host = await evaluar("location.hostname");
  console.log("Página:", host, "|", await evaluar("document.title"));
  assert.equal(host, "music.youtube.com");
  assert.equal(await evaluar(LIMPIAR), '{"a":1}');
  assert.equal(
    await evaluar(`new Response('{"playerAds":[1],"a":1}').json().then((v) => JSON.stringify(v))`),
    '{"a":1}',
  );
  console.log("El bloqueador está activo en la página real.");

  assert.equal(await estado("https://googleads.g.doubleclick.net/pagead/id"), 403);
  assert.equal(await estado(ANUNCIO), 403);
  assert.notEqual(await estado("https://music.youtube.com/robots.txt"), 403);
  console.log("Las peticiones de publicidad se bloquean.");

  // La página no puede pedirle nada a Windows a través de Tauri.
  for (const orden of ["plugin:window|close", "plugin:opener|open_url", "plugin:app|version"]) {
    const respuesta = await evaluar(`(async () => {
      if (!window.__TAURI_INTERNALS__) return "sin acceso";
      return await window.__TAURI_INTERNALS__.invoke(${JSON.stringify(orden)}, { url: "https://example.com" })
        .then(() => "PERMITIDA", () => "rechazada");
    })()`);
    console.log("Orden", orden, "->", respuesta);
    assert.ok(["sin acceso", "rechazada"].includes(respuesta));
  }

  // Solo informa: YouTube puede negarse a reproducir en un servidor de GitHub.
  await pedir("Page.navigate", { url: "https://music.youtube.com/watch?v=dQw4w9WgXcQ" });
  await esperar(10000);
  const tiempo = () => evaluar(`document.querySelector("video")?.currentTime ?? -1`);
  await pedir("Runtime.evaluate", { expression: `document.querySelector("video")?.play()`, userGesture: true });
  await esperar(5000);
  console.log("Con la ventana abierta:", memoria(), "| segundo", await tiempo());

  const visible = () => evaluar("document.visibilityState");
  const esperarEstado = async (esperado) => {
    for (let i = 0; i < 10 && (await visible()) !== esperado; i++) await esperar(1000);
    assert.equal(await visible(), esperado);
  };
  await esperarEstado("visible");
  // Se guarda antes de minimizar: después, Windows puede señalar como principal
  // una ventana interna de la app.
  const [manija, titulo] = pwsh(`
    $p = Get-Process -Id ${app.pid}
    "$($p.MainWindowHandle)|$($p.MainWindowTitle)"`).split("|");
  console.log("Ventana:", manija, titulo);
  assert.equal(titulo, "YT Music Escritorio");
  const cambiarVentana = (modo) => console.log("ShowWindow", modo, "| estaba visible, minimizada ahora:", pwsh(`
    $t = Add-Type -PassThru -Name V -Namespace W -MemberDefinition @'
      [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
      [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
'@
    "$($t::ShowWindow([IntPtr]${manija}, ${modo})), $($t::IsIconic([IntPtr]${manija}))"`));
  cambiarVentana(6);
  await esperarEstado("hidden");
  await esperar(5000);
  console.log("Minimizada:", memoria(), "| segundo", await tiempo());
  cambiarVentana(9);
  await esperarEstado("visible");
  pwsh(`(Get-Process -Id ${app.pid}).CloseMainWindow()`);
  await esperarEstado("hidden");
  const antes = await tiempo();
  await esperar(15000);
  assert.equal(app.exitCode, null, "cerrar la ventana terminó la app");
  console.log("En la bandeja:", memoria(), "| segundo", antes, "->", await tiempo());

  const segunda = spawn(process.argv[2], { stdio: "inherit" });
  await Promise.race([new Promise((ok) => segunda.on("exit", ok)), esperar(15000)]);
  assert.notEqual(segunda.exitCode, null, "se abrió una segunda instancia");
  await esperarEstado("visible");
  console.log("Abrir la app otra vez muestra la ventana existente.");

  const faltan = [];
  for (const s of Object.values(JSON.parse(readFileSync("inyeccion/reglas.json", "utf8")).controles)) {
    const cuantos = await evaluar(`document.querySelectorAll(${JSON.stringify(s)}).length`);
    console.log("Botón", s, "->", cuantos);
    if (!cuantos) faltan.push(s);
  }
  // Muestra qué hay en la página, para saber si YouTube cambió los botones.
  if (faltan.length) {
    console.log("Página:", await evaluar(`JSON.stringify({
      url: location.href,
      texto: document.body.innerText.slice(0, 300),
      partes: [...new Set([...document.querySelectorAll("*")].map((e) => e.localName)
        .filter((n) => /player|bar|app|consent|dialog/.test(n)))],
      botones: [...document.querySelectorAll("button, [role=button]")].slice(0, 60).map((b) =>
        [b.closest("[id]")?.id, b.parentElement?.localName, b.className, b.ariaLabel ?? b.title].join("|")),
    }, null, 1)`));
  }
  ws.close();

  const apagado = await cambiarOpcion("bloquear");
  assert.equal(await apagado.evaluar("location.hostname"), "music.youtube.com");
  assert.equal(await apagado.evaluar(LIMPIAR), '{"adPlacements":[1],"a":1}');
  assert.notEqual(await apagado.estado(ANUNCIO), 403);
  assert.ok(!argumentosNavegador().includes("--disable-gpu"));
  apagado.ws.close();
  console.log("Con el bloqueador apagado, la página queda sin modificar.");

  const sinGrafica = await cambiarOpcion("sinAceleracion");
  assert.equal(await sinGrafica.evaluar("location.hostname"), "music.youtube.com");
  assert.ok(argumentosNavegador().includes("--disable-gpu"));
  assert.equal(await sinGrafica.evaluar(LIMPIAR), '{"adPlacements":[1],"a":1}', "no recordó el bloqueador apagado");
  sinGrafica.ws.close();
  console.log("Sin aceleración gráfica la app abre bien:", memoria());

  const encendido = await cambiarOpcion("bloquear");
  assert.equal(await encendido.evaluar(LIMPIAR), '{"a":1}');
  assert.equal(await encendido.estado(ANUNCIO), 403);
  encendido.ws.close();
  console.log("El bloqueador se puede volver a encender.");
} catch (e) {
  diagnosticar();
  throw e;
} finally {
  app.kill();
  // Al cambiar una opción, la app sigue en otro proceso.
  pwsh("Stop-Process -Name ytmusic-escritorio -Force -ErrorAction SilentlyContinue");
}
