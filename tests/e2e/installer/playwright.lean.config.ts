import config from "./playwright.config";

// The suite's own configuration without videos and traces: a full run records hundreds of
// megabytes of them, and the JSON report already names every failure. Screenshots stay on.
// A sharded run gives every shard its own output directory (E2E_OUTPUT_DIR). E2E_CHROMIUM points
// at a Chromium installed outside Playwright's own cache (the cloud sessions' preinstalled one).
// Each install migrates a database and rewrites an application's `.env`, so the two tests are split
// across shards (`fullyParallel`), each with its own database and application copy, instead of
// both landing on one shard. Each shard still runs a single worker.
const executablePath = process.env.E2E_CHROMIUM?.trim();

export default {
    ...config,
    fullyParallel: true,
    outputDir: process.env.E2E_OUTPUT_DIR?.trim() || config.outputDir,
    use: {
        ...config.use,
        video: "off",
        trace: "off",
        ...(executablePath ? { launchOptions: { ...config.use?.launchOptions, executablePath } } : {}),
    },
};
