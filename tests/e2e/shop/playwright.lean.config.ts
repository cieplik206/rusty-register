import config from "./playwright.config";

// The suite's own configuration without videos and traces: a full run records hundreds of
// megabytes of them, and the JSON report already names every failure. Screenshots stay on.
// A sharded run gives every shard its own output directory (E2E_OUTPUT_DIR). E2E_CHROMIUM points
// at a Chromium installed outside Playwright's own cache (the cloud sessions' preinstalled one).
const executablePath = process.env.E2E_CHROMIUM?.trim();

export default {
    ...config,
    outputDir: process.env.E2E_OUTPUT_DIR?.trim() || config.outputDir,
    use: {
        ...config.use,
        video: "off",
        trace: "off",
        ...(executablePath ? { launchOptions: { ...config.use?.launchOptions, executablePath } } : {}),
    },
};
