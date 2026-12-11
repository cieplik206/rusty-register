#!/usr/bin/env bash
# Run one of the Playwright suites (tests/e2e/{admin,shop,installer}) against the testbench
# application, on a freshly migrated and seeded database and a port of its own.
#
#   tools/e2e/e2e.sh admin                  # whole admin suite
#   tools/e2e/e2e.sh shop -- --grep "@cart" # extra Playwright arguments after --
#
# Results: storage/e2e/results/<suite>.json (Playwright JSON reporter).
# Env: POSTGRES_URL, PSQL (tools/e2e/pg.sh), E2E_PORT (default 8202), E2E_BIN (the testbench
# binary, default target/e2e/testbench from Cargo's `e2e` profile), E2E_CHROMIUM (a Chromium binary
# for Playwright to launch instead of its own), E2E_APP_ROOT (the application directory, default a
# fresh one under storage/e2e/apps with the package's files published into it).
#
# tools/e2e/e2e-sharded.sh runs one shard of the suite through this script and points everything
# the shard writes somewhere of its own: E2E_SHARD (`i/n`), E2E_APP_ROOT, E2E_DATABASE,
# E2E_RESULTS, E2E_STATE_DIR, E2E_OUTPUT_DIR (Playwright's outputDir), E2E_LOG_DIR and
# E2E_SKIP_BUILD (the runner builds the binary once).

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=pg.sh
source "$ROOT/tools/e2e/pg.sh"
SUITE="${1:?admin, shop or installer}"
shift
[[ "${1:-}" == "--" ]] && shift

SHARD="${E2E_SHARD:-}"
DATABASE="${E2E_DATABASE:-rusty_register_e2e}"
RESULTS="${E2E_RESULTS:-$ROOT/storage/e2e/results/$SUITE.json}"
STATE_DIR="${E2E_STATE_DIR:-$ROOT/tests/e2e/$SUITE/.state}"
LOG_DIR="${E2E_LOG_DIR:-$ROOT/storage/logs}"
PORT="${E2E_PORT:-8202}"
URL="http://127.0.0.1:$PORT"
export E2E_BIN="${E2E_BIN:-$ROOT/target/e2e/testbench}"
BIN="$E2E_BIN"

# Checked before anything runs: the database is dropped, and the installer migrates its form's.
pg_runner_database "$DATABASE" || exit 2
if [[ "$SUITE" == installer ]]; then
    pg_installer_target "$DATABASE" || exit 2
fi

# A server left on the port would answer in place of the one started here, against another database.
if lsof -nP -iTCP:"$PORT" -sTCP:LISTEN >/dev/null 2>&1; then
    echo "port $PORT is already taken:" >&2
    lsof -nP -iTCP:"$PORT" -sTCP:LISTEN >&2
    exit 2
fi

[[ -n "${E2E_SKIP_BUILD:-}" ]] || (cd "$ROOT" && cargo build --quiet --profile e2e -p testbench)

if [[ -z "${E2E_APP_ROOT:-}" ]]; then
    E2E_APP_ROOT="$ROOT/storage/e2e/apps/$SUITE"
    prepare_app "$E2E_APP_ROOT"
fi
APP_ROOT="$E2E_APP_ROOT"

# The installer migrates the database its form names and rewrites its application's `.env`: the form
# gets exactly the database created here. The suite stops before the form is sent otherwise.
if [[ "$SUITE" == installer ]]; then
    while IFS='=' read -r key value; do
        export "INSTALLER_$key=$value"
    done < <(pg_installer_env)
    export INSTALLER_DB_DATABASE="$DATABASE" E2E_DATABASE="$DATABASE"
fi

pg_recreate_database "$DATABASE"
if [[ "$SUITE" == installer ]]; then
    # The installer page leaves an empty password out of its request, and the installer then fails
    # on the missing key, so the database gets an owner of its own with a password, and the form
    # gets that owner.
    INSTALLER_DB_USERNAME="${DATABASE}_owner"
    INSTALLER_DB_PASSWORD="$(od -An -N12 -tx1 /dev/urandom | tr -d ' \n')"
    pg_sql -c "DROP ROLE IF EXISTS \"$INSTALLER_DB_USERNAME\"" \
        -c "CREATE ROLE \"$INSTALLER_DB_USERNAME\" LOGIN PASSWORD '$INSTALLER_DB_PASSWORD'" \
        -c "ALTER DATABASE \"$DATABASE\" OWNER TO \"$INSTALLER_DB_USERNAME\""
    export INSTALLER_DB_USERNAME INSTALLER_DB_PASSWORD
fi
rm -rf "$STATE_DIR"
mkdir -p "$LOG_DIR" "$(dirname "$RESULTS")"

# Queued work runs in the request (`sync`), so the indexers a product save dispatches have run when
# the next page reads the indices, and uploads go to the `public` disk, whose files have URLs.
export QUEUE_CONNECTION=sync FILESYSTEM_DISK=public
export DATABASE_URL="$(pg_url "$DATABASE")" APP_URL="$URL" APP_BASE_PATH="$APP_ROOT"

if [[ "$SUITE" != installer ]]; then
    # What `bagisto:install --no-interaction --demo-samples` does to the database, without the
    # installer rewriting the application's `.env`: base seed, sample catalogue, full reindex.
    (cd "$APP_ROOT" && "$BIN" migrate:fresh --force \
        && "$BIN" bagisto:seed --demo-samples \
        && "$BIN" indexer:index --mode=full) >"$LOG_DIR/e2e-setup.log" 2>&1
else
    # The installer's routes use file sessions, since the sessions table doesn't exist before the
    # install; the session driver is fixed when the application boots.
    export SESSION_DRIVER=file
fi
(cd "$APP_ROOT" && exec "$BIN" serve --host 127.0.0.1 --port "$PORT") >"$LOG_DIR/e2e-server.log" 2>&1 &
SERVER=$!

stop_server() {
    kill "$SERVER" 2>/dev/null || true
    wait "$SERVER" 2>/dev/null || true
}
trap stop_server EXIT

READY=
for _ in $(seq 1 120); do
    if ! kill -0 "$SERVER" 2>/dev/null; then
        echo "the server exited before answering; see $LOG_DIR/e2e-server.log" >&2
        exit 2
    fi
    if curl -s -o /dev/null "$URL" && [[ "$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t 2>/dev/null)" == "$SERVER" ]]; then
        READY=1
        break
    fi
    sleep 1
done
[[ -n "$READY" ]] || { echo "the server did not answer on $URL" >&2; exit 2; }

cd "$ROOT/tests/e2e"
set +e
APP_URL="$URL" E2E_APP_ROOT="$APP_ROOT" E2E_STATE_DIR="$STATE_DIR" PLAYWRIGHT_JSON_OUTPUT_NAME="$RESULTS" \
    npx playwright test --config="$SUITE/${E2E_CONFIG:-playwright.lean.config.ts}" --reporter=list,json \
    ${SHARD:+--shard="$SHARD"} "$@"
STATUS=$?
set -e

# Playwright exits 0 when tests were skipped; the run passes only when every test passed once.
node "$ROOT/tools/e2e/report.mjs" check "$RESULTS" "$SUITE" || STATUS=$((STATUS == 0 ? 1 : STATUS))
exit $STATUS
