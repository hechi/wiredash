import { defineConfig } from "@playwright/test";

const baseURL = process.env.E2E_BASE_URL ?? "http://localhost:4817";

export default defineConfig({
  testDir: "./tests",
  fullyParallel: false,
  workers: 1,
  retries: 0,
  timeout: 120_000,
  reporter: [["list"]],
  use: {
    baseURL,
    viewport: { width: 1440, height: 900 },
    colorScheme: "dark",
    locale: "en-US",
    timezoneId: "UTC",
  },
  projects: [
    // Creates users, networks and clients through the API and writes the join keys for the devices.
    { name: "seed", testMatch: "seed.spec.ts" },
    // Drives the UI and writes the screenshots to ../reference.
    { name: "screenshots", testMatch: "screenshots.spec.ts" },
  ],
});
