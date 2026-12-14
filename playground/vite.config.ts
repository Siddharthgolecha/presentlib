/// <reference types="vitest/config" />
import { defineConfig } from "vite";

// `base: "./"` keeps every URL relative so the same build works at
// https://siddharthgolecha.github.io/presentlib/playground/, behind a local preview server and
// from any other sub-path.
export default defineConfig({
  base: "./",
  build: {
    target: "es2022",
    outDir: "dist",
    sourcemap: true,
    assetsInlineLimit: 0,
  },
  worker: { format: "es" },
  server: { port: 5173 },
  preview: { port: 4173 },
  test: {
    environment: "node",
    include: ["tests/**/*.test.ts"],
  },
});
