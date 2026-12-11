#!/usr/bin/env bash
# Run a Playwright suite split into `--shard=i/10`, each shard with the suite's own `workers: 1`
# and `fullyParallel: false`, against a freshly installed application. E2E_PARALLEL shards run at
# once (default 2), each with its own database, port, server, application directory, login state,
# logs, Playwright outputDir and JSON report; only read-only data is shared.
#
#   tools/e2e/e2e-sharded.sh shop
#   E2E_PARALLEL=3 tools/e2e/e2e-sharded.sh admin -- --grep "@sales"
#
# A run lives in storage/e2e/<suite>/. Running the command again resumes it when the run is
# compatible (same suite, shard count, arguments, test list, specs, application set-up and source):
# finished shards are kept, failed ones included; a shard whose process died before its report was
# complete is moved to shard-<i>.attempts/ and run again. An incompatible run is moved to
# storage/e2e/archive/ first. Shards are claimed with an atomic `mkdir`, so two workers never take
# the same one, and a shard still running under a live process is waited for, not restarted.
#
# The merged report (storage/e2e/results/<suite>.json and .md) is written only once all shards are
# complete and together ran every test of the suite exactly once. Exit status: 0 all passed, 1 a
# test failed, 3 a shard is missing or incomplete.
#
# Env: E2E_SHARDS (10, the installer suite 2), E2E_PARALLEL (2), E2E_KEEP_APPS (keep each shard's
# application directory), E2E_CHROMIUM (see e2e.sh), and POSTGRES_URL and PSQL (tools/e2e/pg.sh).

set -uo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=pg.sh
source "$ROOT/tools/e2e/pg.sh"
SUITE="${1:?admin, shop or installer}"
shift
[[ "${1:-}" == "--" ]] && shift
EXTRA=("$@")

# The installer suite's two installs each need a database and an application of their own.
SHARDS="${E2E_SHARDS:-$([[ "$SUITE" == installer ]] && echo 2 || echo 10)}"
PARALLEL="${E2E_PARALLEL:-2}"
CONFIG="$SUITE/${E2E_CONFIG:-playwright.lean.config.ts}"
RUN="$ROOT/storage/e2e/$SUITE"
APPS="$ROOT/storage/e2e/apps"
REPORT=(node "$ROOT/tools/e2e/report.mjs")

# Bump when what a shard's application is set up with changes, so older shards are not resumed.
PROFILE="testbench-1:e2e build profile, .env.example with APP_ENV=local APP_DEBUG=false MAIL_MAILER=log and a generated APP_KEY, published package files"

case "$SUITE" in
    shop) BASE_PORT=8410 ;;
    admin) BASE_PORT=8430 ;;
    installer) BASE_PORT=8450 ;;
    *) echo "unknown suite: $SUITE" >&2; exit 2 ;;
esac

now() { date -u +%Y-%m-%dT%H:%M:%S.000Z; }
# A copy-on-write copy where the file system offers one: `cp -c` on macOS, `--reflink` on Linux.
clone_copy() { cp --reflink=auto "$@" 2>/dev/null || cp -c "$@"; }
alive() { [[ -n "${1:-}" ]] && kill -0 "$1" 2>/dev/null; }
log() { echo "[$(date +%H:%M:%S)] $*"; }

mkdir -p "$RUN" "$APPS"

# One coordinator per run.
if ! mkdir "$RUN/runner.lock" 2>/dev/null; then
    if alive "$(cat "$RUN/runner.lock/pid" 2>/dev/null)"; then
        echo "another runner ($(cat "$RUN/runner.lock/pid")) is working on $RUN" >&2
        exit 2
    fi
    rm -rf "$RUN/runner.lock" && mkdir "$RUN/runner.lock"
fi
echo $$ >"$RUN/runner.lock/pid"
trap 'rm -rf "$RUN/runner.lock"' EXIT

# What the run is: the test list per shard and a fingerprint of everything its results depend on.
LISTS="$(mktemp -d)"
list() {
    (cd "$ROOT/tests/e2e" && APP_URL=http://127.0.0.1:1 npx playwright test --config="$CONFIG" --list \
        --reporter=json "$@" "${EXTRA[@]+"${EXTRA[@]}"}")
}
list >"$LISTS/all.json" || { echo "could not list the $SUITE suite" >&2; exit 2; }
for i in $(seq 1 "$SHARDS"); do
    list --shard="$i/$SHARDS" >"$LISTS/shard-$i.json" || exit 2
done

FINGERPRINT="$(
    {
        echo "$SUITE $SHARDS $CONFIG $PROFILE"
        printf '%s\n' "${EXTRA[@]+"${EXTRA[@]}"}"
        "${REPORT[@]}" ids "$LISTS/all.json"
        for i in $(seq 1 "$SHARDS"); do echo "shard $i"; "${REPORT[@]}" ids "$LISTS/shard-$i.json"; done
        (cd "$ROOT/tests/e2e" && find "$SUITE" helpers -name '*.ts' -not -path '*/node_modules/*' \
            -not -path '*/.state/*' -not -path '*/test-results/*' | sort | xargs shasum)
        git -C "$ROOT" rev-parse HEAD
        git -C "$ROOT" diff HEAD -- src resources database public testbench Cargo.toml Cargo.lock | shasum
    } | shasum -a 256 | cut -d' ' -f1
)"

archive_run() {
    local dest
    dest="$ROOT/storage/e2e/archive/$SUITE-$(date +%Y%m%dT%H%M%S)"
    mkdir -p "$dest"
    find "$RUN" -mindepth 1 -maxdepth 1 -not -name runner.lock -exec mv {} "$dest/" \;
    log "moved the previous, incompatible run to ${dest#"$ROOT"/}"
}

if [[ -f "$RUN/run.json" ]]; then
    if [[ "$(node -p 'require(process.argv[1]).fingerprint' "$RUN/run.json")" == "$FINGERPRINT" ]]; then
        log "resuming $SUITE ($SHARDS shards)"
    else
        archive_run
    fi
elif [[ -n "$(find "$RUN" -mindepth 1 -maxdepth 1 -not -name runner.lock)" ]]; then
    archive_run
fi

if [[ ! -f "$RUN/run.json" ]]; then
    mkdir -p "$RUN/list"
    cp "$LISTS"/*.json "$RUN/list/"
    node -e '
const [file, suite, shards, profile, fingerprint, extra] = process.argv.slice(1);
require("fs").writeFileSync(file, JSON.stringify({ suite, shards: Number(shards), profile, fingerprint,
    extra: JSON.parse(extra), created_at: new Date().toISOString() }, null, 2));
' "$RUN/run.json" "$SUITE" "$SHARDS" "$PROFILE" "$FINGERPRINT" \
        "$(node -e 'console.log(JSON.stringify(process.argv.slice(1)))' -- "${EXTRA[@]+"${EXTRA[@]}"}")"
    log "new run of $SUITE: $SHARDS shards, $PARALLEL at a time"
fi
rm -rf "$LISTS"

# Shards left behind by a runner that died: keep what finished, set the rest aside and run them again.
archive_attempt() {
    local i="$1" dest
    dest="$RUN/shard-$i.attempts/$(date +%Y%m%dT%H%M%S)"
    mkdir -p "$dest"
    for entry in "shard-$i.json" "shard-$i" "shard-$i.claim"; do
        [[ -e "$RUN/$entry" ]] && mv "$RUN/$entry" "$dest/"
    done
    rm -rf "$APPS/$SUITE-s$i"
    log "shard $i/$SHARDS: incomplete attempt moved to ${dest#"$ROOT"/}, queued again"
}

shard_state() { "${REPORT[@]}" shard "$RUN" "$1" | node -p 'JSON.parse(require("fs").readFileSync(0)).state'; }

for i in $(seq 1 "$SHARDS"); do
    if [[ -d "$RUN/shard-$i.claim" ]]; then
        alive "$(cat "$RUN/shard-$i.claim/pid" 2>/dev/null)" && continue
        case "$(shard_state "$i")" in
            passed|failed) ;;
            *) archive_attempt "$i" ;;
        esac
    elif [[ -e "$RUN/shard-$i.json" || -e "$RUN/shard-$i" ]]; then
        archive_attempt "$i"
    fi
done

write_status() {
    local i="$1" file="$RUN/shard-$1/status.json"
    shift
    node -e '
const fs = require("fs");
const [file, ...pairs] = process.argv.slice(1);
const status = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, "utf8")) : {};
for (const pair of pairs) {
    const [key, ...value] = pair.split("=");
    const text = value.join("=");
    status[key] = /^-?\d+$/.test(text) ? Number(text) : text;
}
fs.writeFileSync(file, JSON.stringify(status, null, 2));
' "$file" "$@"
}

run_shard() {
    local i="$1" worker="$2"
    local dir="$RUN/shard-$i" app="$APPS/$SUITE-s$i" port=$((BASE_PORT + i))
    local database="rusty_register_e2e_${SUITE}_s$i" pid status

    # A port another program listens on (a local proxy, say) moves up a thousand, clear of the others.
    while lsof -nP -iTCP:"$port" -sTCP:LISTEN >/dev/null 2>&1; do
        port=$((port + 1000))
    done

    mkdir -p "$dir"
    write_status "$i" "shard=$i" "shards=$SHARDS" "suite=$SUITE" "worker=$worker" \
        "parallel=$PARALLEL" "port=$port" "database=$database" "app_root=$app" "profile=$PROFILE" \
        "started_at=$(now)"
    log "shard $i/$SHARDS: started by worker $worker on port $port, database $database"

    if ! prepare_app "$app" >"$dir/prepare.log" 2>&1; then
        write_status "$i" "exit=97" "ended_at=$(now)"
        log "shard $i/$SHARDS: preparing the application failed; see ${dir#"$ROOT"/}/prepare.log"
        return
    fi

    E2E_SHARD="$i/$SHARDS" E2E_APP_ROOT="$app" E2E_DATABASE="$database" E2E_PORT="$port" \
        E2E_RESULTS="$RUN/shard-$i.json" E2E_STATE_DIR="$dir/state" E2E_OUTPUT_DIR="$dir/test-results" \
        E2E_LOG_DIR="$dir/logs" E2E_SKIP_BUILD=1 \
        "$ROOT/tools/e2e/e2e.sh" "$SUITE" "${EXTRA[@]+"${EXTRA[@]}"}" >"$dir/playwright.log" 2>&1 &
    pid=$!
    echo "$pid" >"$RUN/shard-$i.claim/pid"
    wait "$pid"
    status=$?

    [[ -d "$app/storage/logs" ]] && cp -R "$app/storage/logs" "$dir/logs/app"
    [[ -n "${E2E_KEEP_APPS:-}" ]] || rm -rf "$app"
    write_status "$i" "exit=$status" "ended_at=$(now)"
    log "shard $i/$SHARDS: $(tail -1 "$dir/playwright.log") (exit $status)"
}

worker() {
    local worker="$1" i
    for ((i=worker; i<=SHARDS; i+=PARALLEL)); do
        if mkdir "$RUN/shard-$i.claim" 2>/dev/null; then
            echo "${BASHPID:-$$}" >"$RUN/shard-$i.claim/pid"
            run_shard "$i" "$worker"
        fi
    done
}

(cd "$ROOT" && cargo build --quiet --profile e2e -p testbench) || { echo "cargo build failed" >&2; exit 2; }
# Every shard runs this build, whatever cargo writes to target/ while the run lasts.
mkdir -p "$RUN" && cp "$ROOT/target/e2e/testbench" "$RUN/testbench"
export E2E_BIN="$RUN/testbench"

WORKERS=()
for w in $(seq 1 "$PARALLEL"); do
    worker "$w" &
    WORKERS+=($!)
done
wait "${WORKERS[@]}"

# Shards another process still runs (a runner that was replaced) are waited for, not taken over.
for i in $(seq 1 "$SHARDS"); do
    while alive "$(cat "$RUN/shard-$i.claim/pid" 2>/dev/null)"; do
        sleep 30
    done
done

mkdir -p "$ROOT/storage/e2e/results"
"${REPORT[@]}" merge "$RUN" "$SHARDS" "$ROOT/storage/e2e/results/$SUITE.json" "$ROOT/storage/e2e/results/$SUITE.md"
