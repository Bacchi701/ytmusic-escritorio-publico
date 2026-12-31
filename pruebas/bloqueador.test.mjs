import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import vm from "node:vm";

const leer = (n) => readFileSync(new URL(`../inyeccion/${n}`, import.meta.url), "utf8");
const script = leer("bloqueador.js").replace("__REGLAS__", () => leer("reglas.json"));

function cargar({ host = "music.youtube.com", marco = false, reproductor = null } = {}) {
  const revisiones = [];
  const eventos = {};
  class Response {
    constructor(texto) { this.texto = texto; }
    async json() { return JSON.parse(this.texto); }
  }
  const ctx = vm.createContext({
    Response,
    location: { hostname: host },
    document: {
      addEventListener: (nombre, f) => (eventos[nombre] = f),
      querySelector: (s) => (s === "#movie_player.ad-showing" ? reproductor : null),
    },
    setInterval: (f) => revisiones.push(f),
  });
  ctx.window = ctx;
  ctx.top = marco ? {} : ctx;
  vm.runInContext(script, ctx);
  return { ctx, revisiones, eventos, parse: (t) => vm.runInContext("JSON.parse", ctx)(t) };
}

const respuesta = JSON.stringify({
  videoDetails: { title: "Canción" },
  streamingData: { formats: [1] },
  adPlacements: [{}], playerAds: [{}], adSlots: [{}], adBreakHeartbeatParams: "x",
});
const limpio = { videoDetails: { title: "Canción" }, streamingData: { formats: [1] } };
const plano = (v) => JSON.parse(JSON.stringify(v));

test("JSON.parse quita los anuncios y conserva la canción", () => {
  assert.deepEqual(plano(cargar().parse(respuesta)), limpio);
});

test("quita los anuncios anidados en playerResponse", () => {
  const { parse } = cargar();
  assert.deepEqual(plano(parse(`{"playerResponse":${respuesta},"a":1}`)), { playerResponse: limpio, a: 1 });
});

test("Response.json quita los anuncios", async () => {
  const { ctx } = cargar();
  assert.deepEqual(plano(await new ctx.Response(respuesta).json()), limpio);
});

test("deja igual los valores que no son objetos y los errores", () => {
  const { parse } = cargar();
  assert.equal(parse("null"), null);
  assert.equal(parse("3"), 3);
  assert.deepEqual(plano(parse("[1,2]")), [1, 2]);
  assert.throws(() => parse("{mal"));
});

test("conserva la función reviver de JSON.parse", () => {
  const { ctx } = cargar();
  assert.equal(vm.runInContext(`JSON.parse("2", (k, v) => v * 2)`, ctx), 4);
});

for (const caso of [{ host: "accounts.google.com" }, { host: "music.youtube.com.malo.com" }, { marco: true }]) {
  test(`no actúa en ${JSON.stringify(caso)}`, () => {
    const { parse, revisiones, eventos } = cargar(caso);
    assert.ok("adPlacements" in parse(respuesta));
    assert.equal(revisiones.length, 0);
    assert.deepEqual(eventos, {});
  });
}

test("pulsa el botón de omitir si existe", () => {
  let pulsado = 0;
  const { revisiones } = cargar({ reproductor: { querySelector: () => ({ click: () => pulsado++ }) } });
  revisiones[0]();
  assert.equal(pulsado, 1);
});

test("sin botón, avanza el anuncio hasta el final", () => {
  const video = { duration: 15, currentTime: 0 };
  const { revisiones } = cargar({ reproductor: { querySelector: (s) => (s === "video" ? video : null) } });
  revisiones[0]();
  assert.equal(video.currentTime, 15);
});

test("omite el anuncio en cuanto empieza a sonar", () => {
  const video = { duration: 15, currentTime: 0 };
  const { eventos } = cargar({ reproductor: { querySelector: (s) => (s === "video" ? video : null) } });
  eventos.playing();
  assert.equal(video.currentTime, 15);
});

test("sin anuncio no hace nada", () => {
  cargar().revisiones[0]();
});
