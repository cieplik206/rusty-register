import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

test("the starter check preserves an occupied directory, including hidden files", (t) => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "starter guard "));
    t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
    const marker = path.join(dir, ".existing-project");
    fs.writeFileSync(marker, "keep me");

    const script = fileURLToPath(new URL("./check.sh", import.meta.url));
    const result = spawnSync("bash", [script, dir], {
        env: { ...process.env, STARTER_GENERATED: "0", STARTER_DATABASE: "rusty_register_starter", GIT_ALLOW_PROTOCOL: "file" },
        encoding: "utf8",
    });

    assert.equal(result.error, undefined);
    assert.notEqual(result.status, 0);
    assert.deepEqual(fs.readdirSync(dir), [".existing-project"]);
    assert.equal(fs.readFileSync(marker, "utf8"), "keep me");
});
