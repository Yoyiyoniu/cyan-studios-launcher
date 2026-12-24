import assert from "node:assert/strict";
import { test } from "node:test";

import worker from "./index.js";

const ORIGIN = "https://gate.example";

function environment({ pack = "contenido", etag = "v1" } = {}) {
  const object = { etag, size: pack?.length };
  return {
    PACKS: {
      head: async () => (pack === null ? null : object),
      // Como R2: si la condición falla devuelve los metadatos sin `body`.
      get: async (_key, { onlyIf }) => {
        if (pack === null) return null;
        return onlyIf.etagMatches === etag ? { ...object, body: pack } : object;
      },
    },
  };
}

const get = (env, url) => worker.fetch(new Request(url), env);

test("entrega la versión publicada y un enlace que la descarga", async () => {
  const env = environment();
  const response = await get(env, ORIGIN);
  assert.equal(response.status, 200);
  const ticket = await response.json();
  assert.equal(ticket.version, "v1");
  assert.equal(ticket.size, 9);

  const download = await get(env, ticket.url);
  assert.equal(download.status, 200);
  assert.equal(download.headers.get("content-length"), "9");
  assert.equal(await download.text(), "contenido");
});

test("un enlace de una versión reemplazada no entrega otro archivo", async () => {
  const { url } = await (await get(environment(), ORIGIN)).json();
  assert.equal((await get(environment({ etag: "v2" }), url)).status, 404);
});

test("sin modpack publicado se avisa", async () => {
  assert.equal((await get(environment({ pack: null }), ORIGIN)).status, 503);
});
