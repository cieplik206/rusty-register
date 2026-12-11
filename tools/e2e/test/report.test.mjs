// Exit codes of tools/e2e/report.mjs for the outcomes a Playwright run can end with.
//
//   node --test tools/e2e/test/

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const REPORT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "report.mjs");

const RESULTS = {
    passed: { status: "expected", results: ["passed"] },
    failed: { status: "unexpected", results: ["failed"] },
    skipped: { status: "skipped", results: ["skipped"] },
    flaky: { status: "flaky", results: ["failed", "passed"] },
    listed: { status: "expected", results: [] },
};

function spec(title, kind) {
    const { status, results } = RESULTS[kind];

    return {
        title,
        file: "suite.spec.ts",
        line: Number(title.replace(/\D/g, "")),
        tests: [
            {
                projectName: "chromium",
                expectedStatus: kind === "skipped" ? "skipped" : "passed",
                status,
                results: results.map((result) => ({ status: result })),
            },
        ],
    };
}

function report(specs, errors = []) {
    const count = (status) => specs.filter((s) => s.tests[0].status === status && s.tests[0].results.length).length;

    return {
        suites: [{ title: "suite.spec.ts", specs }],
        errors,
        stats: {
            startTime: "2026-12-09T10:00:00.000Z",
            duration: 1000,
            expected: count("expected"),
            unexpected: count("unexpected"),
            flaky: count("flaky"),
            skipped: count("skipped"),
        },
    };
}

function write(file, value) {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, JSON.stringify(value));
}

// A sharded run: shards[i] lists [title, outcome] pairs; `omit` drops titles from a shard's report.
function sharded(shards, { omit = [], errors = [] } = {}) {
    const run = fs.mkdtempSync(path.join(os.tmpdir(), "report-test-"));
    const all = shards.flat().map(([title]) => spec(title, "listed"));

    write(path.join(run, "list", "all.json"), report(all));
    shards.forEach((entries, index) => {
        const i = index + 1;
        const ran = entries.filter(([title]) => !omit.includes(title));

        write(path.join(run, "list", `shard-${i}.json`), report(entries.map(([title]) => spec(title, "listed"))));
        write(path.join(run, `shard-${i}.json`), report(ran.map(([title, kind]) => spec(title, kind)), i === 1 ? errors : []));
        write(path.join(run, `shard-${i}`, "status.json"), {
            started_at: "2026-12-09T10:00:00.000Z",
            ended_at: "2026-12-09T10:01:00.000Z",
            exit: 0,
            suite: "shop",
            parallel: 2,
        });
    });

    return run;
}

function merge(run, shards) {
    return spawnSync(process.execPath, [REPORT, "merge", run, String(shards), path.join(run, "out.json"), path.join(run, "out.md")], {
        encoding: "utf8",
    });
}

function check(value) {
    const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "report-test-")), "report.json");
    write(file, value);

    return spawnSync(process.execPath, [REPORT, "check", file, "shop"], { encoding: "utf8" });
}

test("a complete run where every test passed once exits 0", () => {
    const result = merge(sharded([[["t1", "passed"], ["t2", "passed"]], [["t3", "passed"]]]), 2);

    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /3 tests, each run once: 3 passed, 0 failed, 0 flaky, 0 skipped\./);
    assert.equal(check(report([spec("t1", "passed")])).status, 0);
});

test("a failed test fails the run", () => {
    assert.equal(merge(sharded([[["t1", "passed"]], [["t2", "failed"]]]), 2).status, 1);
    assert.equal(check(report([spec("t1", "passed"), spec("t2", "failed")])).status, 1);
});

test("a failed shard process fails the merge even when its tests passed", () => {
    const run = sharded([[["t1", "passed"]], [["t2", "passed"]]]);
    const file = path.join(run, "shard-2", "status.json");
    write(file, { ...JSON.parse(fs.readFileSync(file, "utf8")), exit: 7 });

    const result = merge(run, 2);

    assert.equal(result.status, 1);
    assert.match(fs.readFileSync(path.join(run, "out.md"), "utf8"), /shard 2 process exited with code 7/);
    const merged = JSON.parse(fs.readFileSync(path.join(run, "out.json"), "utf8"));
    assert.equal(check(merged).status, 1);
});

test("a skipped test fails the run, even with nothing failed", () => {
    const result = merge(sharded([[["t1", "skipped"]]]), 1);

    assert.equal(result.status, 1);
    assert.match(result.stdout, /0 passed, 0 failed, 0 flaky, 1 skipped/);
    assert.equal(check(report([spec("t1", "skipped")])).status, 1);
});

test("a flaky test fails the run", () => {
    assert.equal(merge(sharded([[["t1", "flaky"]], [["t2", "passed"]]]), 2).status, 1);
    assert.equal(check(report([spec("t1", "flaky")])).status, 1);
});

test("an incomplete shard is not merged", () => {
    const run = sharded([[["t1", "passed"], ["t2", "passed"]], [["t3", "passed"]]], { omit: ["t2"] });
    const result = merge(run, 2);

    assert.equal(result.status, 3);
    assert.match(result.stderr, /shard 1\/2: incomplete \(1 assigned tests absent\)/);
    assert.equal(fs.existsSync(path.join(run, "out.json")), false);
});

test("a test that never ran fails a single run", () => {
    assert.equal(check(report([spec("t1", "passed"), spec("t2", "listed")])).status, 1);
});

test("an error of the whole run fails it", () => {
    const errors = [{ message: "Error: global setup failed" }];

    assert.equal(merge(sharded([[["t1", "passed"]]], { errors }), 1).status, 1);
    assert.equal(check(report([spec("t1", "passed")], errors)).status, 1);
});

test("a run without tests fails", () => {
    assert.equal(check(report([])).status, 1);
});
