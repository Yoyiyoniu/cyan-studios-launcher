const PACK_KEY = "pack.mrpack";

const fail = (status, error) => Response.json({ error }, { status });

/** Describe el modpack publicado y dónde descargar exactamente esa versión. */
async function describePack(request, env) {
  const pack = await env.PACKS.head(PACK_KEY);
  if (!pack) return fail(503, "No hay modpack publicado");

  const url = new URL("/pack", request.url);
  url.searchParams.set("version", pack.etag);
  return Response.json({ url: url.href, version: pack.etag, size: pack.size });
}

async function downloadPack(url, env) {
  const version = url.searchParams.get("version") ?? "";
  const pack = await env.PACKS.get(PACK_KEY, { onlyIf: { etagMatches: version } });
  if (!pack?.body) return fail(404, "Esta versión ya no está publicada");
  return new Response(pack.body, {
    headers: {
      "content-length": String(pack.size),
      "content-type": "application/octet-stream",
    },
  });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (request.method === "GET" && url.pathname === "/") return describePack(request, env);
    if (request.method === "GET" && url.pathname === "/pack") return downloadPack(url, env);
    return fail(404, "No encontrado");
  },
};
