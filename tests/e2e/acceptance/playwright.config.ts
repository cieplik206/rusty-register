/**
 * The admin panel's acceptance run against an installed shop (tools/acceptance/run.sh): a custom
 * panel prefix, two add-on packages, two admin roles, desktop and phone widths, and a second
 * palette. The runner passes the shop's URL, prefix, directory and seeded ids in the environment.
 */
import { defineConfig, devices } from "@playwright/test";

const url = process.env.ACCEPTANCE_URL ?? "http://127.0.0.1:8750";
// A Chromium to launch instead of the one Playwright installs, as the other suites take it.
const executablePath = process.env.E2E_CHROMIUM?.trim();

export default defineConfig({
    testDir: ".",
    timeout: 90 * 1000,
    expect: { timeout: 15 * 1000 },
    outputDir: process.env.ACCEPTANCE_OUTPUT_DIR ?? "./test-results",
    fullyParallel: false,
    workers: 1,
    retries: 0,
    reporter: [["list"]],
    use: {
        baseURL: `${url}/`,
        screenshot: { mode: "only-on-failure", fullPage: true },
        trace: "off",
        launchOptions: executablePath ? { executablePath } : {},
        actionTimeout: 15 * 1000,
        navigationTimeout: 30 * 1000,
    },
    projects: [
        { name: "desktop", use: { ...devices["Desktop Chrome"], viewport: { width: 1366, height: 900 } } },
    ],
});
