import { defineConfig, devices } from "@playwright/test";

// Serves the already-built `dist/` (run `npm run build` first; CI builds it in an earlier step).
// PLAYGROUND_BASE mounts it under a sub-path, e.g. /presentlib/playground/ for GitHub Pages parity.
const base = (() => {
  let b = process.env.PLAYGROUND_BASE || "/";
  if (!b.startsWith("/")) b = `/${b}`;
  if (!b.endsWith("/")) b += "/";
  return b;
})();
const port = Number(process.env.PORT || 4173);
const baseURL = `http://127.0.0.1:${port}${base}`;

export default defineConfig({
  testDir: "./e2e",
  testMatch: /.*\.spec\.ts/,
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  workers: process.env.CI ? 2 : undefined,
  reporter: process.env.CI ? [["github"], ["list"]] : [["list"]],
  use: {
    baseURL,
    trace: "retain-on-failure",
    acceptDownloads: true,
  },
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"] } },
    { name: "firefox", use: { ...devices["Desktop Firefox"] } },
    { name: "webkit", use: { ...devices["Desktop Safari"] } },
  ],
  webServer: {
    command: "node e2e/serve.mjs",
    url: baseURL,
    reuseExistingServer: !process.env.CI,
    env: { PLAYGROUND_BASE: base, PORT: String(port) },
    timeout: 30_000,
  },
});
