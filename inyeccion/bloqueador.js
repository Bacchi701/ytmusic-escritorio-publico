// Quita los anuncios de YouTube Music. Se ejecuta antes que el código de la página.
//
// La respuesta del servidor para cada canción indica qué anuncios poner. Aquí se
// borra esa parte antes de que el reproductor la lea. Si aun así empieza un
// anuncio, se omite.
//
// Al compilar, la marca de más abajo se reemplaza por el contenido de reglas.json.
(() => {
  "use strict";

  // WebView2 también carga este script en los marcos internos y en la página de
  // inicio de sesión de Google: ahí no debe tocar nada.
  if (window.location.hostname !== "music.youtube.com" || window.top !== window) return;

  const reglas = __REGLAS__;

  const esObjeto = (v) => typeof v === "object" && v !== null && !Array.isArray(v);

  function limpiar(valor) {
    if (!esObjeto(valor)) return valor;
    for (const campo of reglas.camposDeAnuncios) {
      if (campo in valor) delete valor[campo];
    }
    for (const contenedor of reglas.contenedores) limpiar(valor[contenedor]);
    return valor;
  }

  // Un fallo del bloqueador nunca debe impedir que la página reciba sus datos.
  function limpiarSinFallar(valor) {
    try {
      return limpiar(valor);
    } catch {
      return valor;
    }
  }

  const parseOriginal = JSON.parse;
  JSON.parse = function parse(...args) {
    return limpiarSinFallar(parseOriginal.apply(this, args));
  };

  const jsonOriginal = Response.prototype.json;
  Response.prototype.json = async function json() {
    return limpiarSinFallar(await jsonOriginal.call(this));
  };

  function omitirAnuncio() {
    const reproductor = document.querySelector(reglas.reproductorConAnuncio);
    if (!reproductor) return;
    const boton = reproductor.querySelector(reglas.botonesOmitir.join(","));
    if (boton) {
      boton.click();
      return;
    }
    const video = reproductor.querySelector("video");
    if (video && Number.isFinite(video.duration) && video.duration > 0) {
      video.currentTime = video.duration;
    }
  }

  // Los eventos del video avisan al instante, también con la app en la bandeja,
  // donde el navegador puede atrasar los temporizadores.
  for (const evento of ["loadedmetadata", "playing", "timeupdate"]) {
    document.addEventListener(evento, omitirAnuncio, true);
  }
  setInterval(omitirAnuncio, reglas.revisarCadaMs);
})();
