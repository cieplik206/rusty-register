// Checks and merges the Playwright JSON reports of a sharded run (tools/e2e/e2e-sharded.sh).
//
//   node report.mjs ids <list.json>                  test ids of a `--list --reporter=json` report
//   node report.mjs check <report.json> [label]      did a single run pass? (tools/e2e/e2e.sh)
//   node report.mjs shard <run dir> <i>              is shard i complete? (prints JSON)
//   node report.mjs merge <run dir> <n> <out.json> <out.md>
//
// A run passes when every test it holds passed exactly once, on its first attempt, and the run
// itself reported no error: a skipped, flaky, retried or failed test fails it, and so does a run
// with no tests. A shard is complete when its report holds every test `--list --shard=i/n`
// assigned to it, each once, and nothing else. `merge` writes nothing until all n shards are
// complete and every test of the suite ran exactly once; it exits 0 when all passed, 1 when a
// test or a run did not pass and 3 when a shard is missing or incomplete. `check` exits 0 or 1.

import fs from "fs";
import path from "path";
import { pathToFileURL } from "url";

function tests(report) {
    const found = [];

    const walk = (suite, titles) => {
        for (const spec of suite.specs ?? []) {
            for (const test of spec.tests) {
                found.push({
                    id: `${spec.file}:${spec.line} › ${[...titles, spec.title].join(" › ")} [${test.projectName}]`,
                    test,
                    spec,
                });
            }
        }

        for (const child of suite.suites ?? []) {
            walk(child, [...titles, child.title]);
        }
    };

    for (const suite of report.suites ?? []) {
        walk(suite, []);
    }

    return found;
}

// The outcome of one test: `passed` only for a single result that passed.
export function outcome(test) {
    const results = test.results ?? [];

    if (test.status === "flaky") return "flaky";
    if (test.status === "skipped" || results.some((r) => r.status === "skipped")) return "skipped";
    if (results.length === 0) return "not run";
    if (results.length > 1) return test.status === "expected" ? "retried" : "failed";
    if (test.status !== "expected" || results[0].status !== "passed") return "failed";

    return "passed";
}

// Counts a report's tests by outcome and decides whether the run passed.
export function verdict(report) {
    const counts = { passed: 0, failed: 0, flaky: 0, skipped: 0, retried: 0, "not run": 0 };
    const problems = [];

    for (const { id, test } of tests(report)) {
        const result = outcome(test);
        counts[result] += 1;

        if (result !== "passed") problems.push(`${result}: ${id}`);
    }

    const errors = (report.errors ?? []).map((e) => (e.message ?? String(e)).split("\n")[0]);
    const total = Object.values(counts).reduce((sum, count) => sum + count, 0);

    for (const error of errors) problems.push(`run error: ${error}`);
    if (total === 0) problems.push("the run holds no tests");

    return { ok: problems.length === 0, counts, total, problems };
}

function countsLine(counts) {
    return (
        `${counts.passed} passed, ${counts.failed} failed, ${counts.flaky} flaky, ${counts.skipped} skipped` +
        (counts.retried ? `, ${counts.retried} retried` : "") +
        (counts["not run"] ? `, ${counts["not run"]} not run` : "")
    );
}

function read(file) {
    return JSON.parse(fs.readFileSync(file, "utf8"));
}

function readStatus(run, i) {
    const file = path.join(run, `shard-${i}`, "status.json");

    return fs.existsSync(file) ? read(file) : null;
}

function readShardReport(file, shard, status) {
    const report = read(file);
    if (status?.exit != null && status.exit !== 0) {
        report.errors = [...(report.errors ?? []), { message: `shard ${shard} process exited with code ${status.exit}` }];
    }
    return report;
}

function shardState(run, i) {
    const resultFile = path.join(run, `shard-${i}.json`);
    const expected = new Set(tests(read(path.join(run, "list", `shard-${i}.json`))).map((t) => t.id));
    const status = readStatus(run, i);

    if (!fs.existsSync(resultFile)) {
        return { shard: i, state: "missing", reason: "no report", status };
    }

    let report;

    try {
        report = readShardReport(resultFile, i, status);
    } catch (error) {
        return { shard: i, state: "incomplete", reason: `unreadable report: ${error.message}`, status };
    }

    const seen = new Map();
    const notRun = [];
    const foreign = [];

    for (const { id, test } of tests(report)) {
        seen.set(id, (seen.get(id) ?? 0) + 1);

        if (!expected.has(id)) {
            foreign.push(id);
        } else if (outcome(test) === "not run") {
            notRun.push(id);
        }
    }

    const absent = [...expected].filter((id) => !seen.has(id));
    const repeated = [...seen].filter(([, count]) => count > 1).map(([id]) => id);
    const globalErrors = (report.errors ?? []).map((e) => e.message ?? "").filter((m) => /Timed out waiting/.test(m));

    const problems = [];

    if (absent.length) problems.push(`${absent.length} assigned tests absent`);
    if (notRun.length) problems.push(`${notRun.length} tests did not run`);
    if (foreign.length) problems.push(`${foreign.length} tests of other shards`);
    if (repeated.length) problems.push(`${repeated.length} tests reported twice`);
    if (globalErrors.length) problems.push("global timeout");
    if (status && status.ended_at === undefined) problems.push("shard still marked running");

    const { ok, counts, problems: failures } = verdict(report);

    if (problems.length) {
        return { shard: i, state: "incomplete", reason: problems.join(", "), counts, status, absent, notRun, foreign, repeated };
    }

    return { shard: i, state: ok ? "passed" : "failed", counts, status, tests: expected.size, failures };
}

function time(iso) {
    return iso ? iso.replace("T", " ").replace(/\.\d+Z$/, "Z") : "?";
}

function minutes(ms) {
    return `${(ms / 60000).toFixed(1)} min`;
}

function merge(run, n, out, summary) {
    const states = [];

    for (let i = 1; i <= n; i++) {
        states.push(shardState(run, i));
    }

    const open = states.filter((s) => !["passed", "failed"].includes(s.state));

    if (open.length) {
        for (const s of open) {
            console.error(`shard ${s.shard}/${n}: ${s.state} (${s.reason})`);
        }

        console.error(`not merged: ${open.length} of ${n} shards are not accounted for`);

        return 3;
    }

    const reports = states.map((s) => readShardReport(path.join(run, `shard-${s.shard}.json`), s.shard, s.status));
    const all = new Set(tests(read(path.join(run, "list", "all.json"))).map((t) => t.id));
    const seen = new Map();

    reports.forEach((report, index) => {
        for (const { id } of tests(report)) {
            seen.set(id, [...(seen.get(id) ?? []), index + 1]);
        }
    });

    const repeated = [...seen].filter(([, shards]) => shards.length > 1);
    const missing = [...all].filter((id) => !seen.has(id));
    const extra = [...seen.keys()].filter((id) => !all.has(id));

    if (repeated.length || missing.length || extra.length) {
        for (const [id, shards] of repeated) console.error(`repeated in shards ${shards.join(", ")}: ${id}`);
        for (const id of missing) console.error(`never ran: ${id}`);
        for (const id of extra) console.error(`not in the suite's list: ${id}`);
        console.error("not merged: the shards do not partition the suite");

        return 3;
    }

    const merged = {
        ...reports[0],
        suites: reports.flatMap((r) => r.suites),
        errors: reports.flatMap((r) => r.errors ?? []),
        stats: { ...reports[0].stats },
    };

    for (const key of ["expected", "unexpected", "flaky", "skipped"]) {
        merged.stats[key] = reports.reduce((sum, r) => sum + r.stats[key], 0);
    }

    const result = verdict(merged);

    const intervals = states.map((s) => ({
        shard: s.shard,
        start: Date.parse(s.status?.started_at ?? reports[s.shard - 1].stats.startTime),
        end: Date.parse(s.status?.ended_at ?? reports[s.shard - 1].stats.startTime) || 0,
        ...s,
    }));

    const wall = Math.max(...intervals.map((s) => s.end)) - Math.min(...intervals.map((s) => s.start));
    const serial = intervals.reduce((sum, s) => sum + (s.end - s.start), 0);

    merged.stats.startTime = new Date(Math.min(...intervals.map((s) => s.start))).toISOString();
    merged.stats.duration = wall;

    fs.writeFileSync(out, JSON.stringify(merged, null, 2));

    const overlaps = [];

    for (const a of intervals) {
        for (const b of intervals) {
            if (a.shard < b.shard && a.start < b.end && b.start < a.end) {
                overlaps.push([a, b]);
            }
        }
    }

    const failures = reports.flatMap((report, index) => [
        ...tests(report)
            .filter(({ test }) => outcome(test) !== "passed")
            .map(({ id, test }) => {
                const error = test.results.at(-1)?.error?.message ?? "";

                return `- shard ${index + 1}, ${outcome(test)}: ${id}\n  ${error.split("\n")[0].replace(/\u001b\[[0-9;]*m/g, "")}`;
            }),
        ...(report.errors ?? []).map((e) => `- shard ${index + 1}, run error: ${(e.message ?? String(e)).split("\n")[0]}`),
    ]);

    const first = states[0].status ?? {};
    const lines = [
        `# Playwright ${first.target ?? ""} ${first.suite ?? ""}: ${n} shards`,
        "",
        `${all.size} tests, each run once: ${countsLine(result.counts)}.`,
        "",
        `Wall time ${minutes(wall)}; the shards' own durations add up to ${minutes(serial)}, so running them ` +
            `${first.parallel ?? "?"} at a time saved ${minutes(serial - wall)} (${((1 - wall / serial) * 100).toFixed(0)}%).`,
        "",
        "| Shard | Started | Ended | Duration | Port | Database | Tests | Passed | Failed | Skipped | Exit |",
        "|---|---|---|---|---|---|---|---|---|---|---|",
        ...intervals.map(
            (i) =>
                `| ${i.shard}/${n} | ${time(i.status?.started_at)} | ${time(i.status?.ended_at)} | ${minutes(i.end - i.start)} | ` +
                `${i.status?.port ?? "?"} | ${i.status?.database ?? "?"} | ${i.tests} | ${i.counts.passed} | ${i.counts.failed} | ` +
                `${i.counts.skipped} | ${i.status?.exit ?? "?"} |`,
        ),
        "",
        "## Overlapping shards",
        "",
        ...(overlaps.length
            ? overlaps.map(
                  ([a, b]) =>
                      `- shards ${a.shard} and ${b.shard} ran together for ${minutes(Math.min(a.end, b.end) - Math.max(a.start, b.start))}: ` +
                      `ports ${a.status?.port} / ${b.status?.port}, databases ${a.status?.database} / ${b.status?.database}`,
              )
            : ["- none"]),
        "",
        "## Failures",
        "",
        ...(failures.length ? failures : ["- none"]),
        "",
    ];

    fs.writeFileSync(summary, lines.join("\n"));
    console.log(lines.slice(0, 5).join("\n"));

    return result.ok && states.every((s) => s.state === "passed") ? 0 : 1;
}

function check(file, label) {
    let report;

    try {
        report = read(file);
    } catch (error) {
        console.error(`unreadable report ${file}: ${error.message}`);

        return 1;
    }

    const result = verdict(report);

    // The summary comes last: the sharded runner logs a shard's last line.
    for (const problem of result.problems) console.log(`  ${problem}`);
    console.log(`${label ? `${label}: ` : ""}${countsLine(result.counts)}${result.ok ? "" : " (not passed)"}`);

    return result.ok ? 0 : 1;
}

export function main(argv) {
    const [command, ...args] = argv;

    switch (command) {
        case "ids":
            console.log(tests(read(args[0])).map((t) => t.id).sort().join("\n"));
            return 0;
        case "check":
            return check(args[0], args[1]);
        case "shard":
            console.log(JSON.stringify(shardState(args[0], Number(args[1]))));
            return 0;
        case "merge":
            return merge(args[0], Number(args[1]), args[2], args[3]);
        default:
            console.error("usage: report.mjs ids|check|shard|merge ...");
            return 2;
    }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
    process.exit(main(process.argv.slice(2)));
}
