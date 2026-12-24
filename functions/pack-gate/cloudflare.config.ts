import { bindings, defineConfig } from "cf/config";
import * as entrypoint from "./src/index.js" with { type: "cf-worker" };

export default defineConfig({
  worker: {
    name: "pack-gate",
    entrypoint,
    compatibilityDate: "2026-12-01",
    workersDev: true,
    previewUrls: false,
    observability: { enabled: true },
    env: {
      PACKS: bindings.r2({ name: "cyan-packs" }),
    },
  },
});
