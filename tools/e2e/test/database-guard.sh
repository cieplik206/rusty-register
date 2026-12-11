#!/usr/bin/env bash
# The e2e runner refuses a database it didn't name, and an installer form aimed elsewhere, before
# psql runs. A stand-in psql counts its calls; a stand-in binary stops the run once psql has run.
#
#   tools/e2e/test/database-guard.sh

set -uo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

cat >"$WORK/psql" <<'EOF'
#!/usr/bin/env bash
echo "$*" >>"$PSQL_CALLS"
EOF
cat >"$WORK/testbench" <<'EOF'
#!/usr/bin/env bash
exit 1
EOF
chmod +x "$WORK/psql" "$WORK/testbench"
mkdir -p "$WORK/app"

FAILED=0
PORT=$((20000 + RANDOM % 20000))

# run <suite> [VAR=value...]: the runner's exit status and psql's call count, as "status calls".
run() {
    local suite="$1" calls="$WORK/calls"
    shift
    : >"$calls"
    env -u E2E_DATABASE -u INSTALLER_DB_DATABASE -u INSTALLER_DB_HOST -u INSTALLER_DB_PORT \
        -u INSTALLER_DB_CONNECTION \
        PSQL="$WORK/psql" PSQL_CALLS="$calls" E2E_BIN="$WORK/testbench" E2E_APP_ROOT="$WORK/app" \
        E2E_SKIP_BUILD=1 E2E_PORT="$PORT" E2E_LOG_DIR="$WORK/logs" E2E_STATE_DIR="$WORK/state" \
        E2E_RESULTS="$WORK/results/$suite.json" POSTGRES_URL=postgres://postgres@127.0.0.1:5432 "$@" \
        "$ROOT/tools/e2e/e2e.sh" "$suite" >"$WORK/out" 2>&1
    echo "$? $(wc -l <"$calls" | tr -d ' ')"
}

refused() {
    local description="$1"
    shift
    read -r status calls < <(run "$@")
    if [[ "$status" -ne 0 && "$calls" -eq 0 ]]; then
        echo "ok - refused: $description (exit $status, psql calls 0)"
    else
        echo "not ok - refused: $description (exit $status, psql calls $calls)"
        sed 's/^/    /' "$WORK/out"
        FAILED=1
    fi
}

accepted() {
    local description="$1"
    shift
    read -r status calls < <(run "$@")
    if [[ "$calls" -gt 0 ]]; then
        echo "ok - accepted: $description (psql calls $calls)"
    else
        echo "not ok - accepted: $description (exit $status, psql calls 0)"
        sed 's/^/    /' "$WORK/out"
        FAILED=1
    fi
}

refused "the maintenance database" shop E2E_DATABASE=postgres
refused "the package's development database" admin E2E_DATABASE=rusty_register
refused "a name with SQL in it" shop 'E2E_DATABASE=rusty_register_e2e"; DROP DATABASE x; --'
refused "a runner prefix with a suffix" shop E2E_DATABASE=rusty_register_e2e_shop_s1_copy
refused "a shard of an unknown suite" shop E2E_DATABASE=rusty_register_e2e_other_s1
refused "an installer form naming another database" installer E2E_DATABASE=rusty_register_e2e_installer_s1 \
    INSTALLER_DB_DATABASE=rusty_register
refused "an installer form on another host" installer INSTALLER_DB_HOST=db.example.com
refused "an installer form on another port" installer INSTALLER_DB_PORT=5433
refused "an installer database outside the set" installer E2E_DATABASE=shop INSTALLER_DB_DATABASE=shop

accepted "a single run" shop
accepted "a shard" admin E2E_DATABASE=rusty_register_e2e_admin_s10
accepted "an installer shard with its own form" installer E2E_DATABASE=rusty_register_e2e_installer_s2 \
    INSTALLER_DB_DATABASE=rusty_register_e2e_installer_s2

# pg.sh refuses on its own, for scripts that source it.
: >"$WORK/calls"
if (PSQL="$WORK/psql" PSQL_CALLS="$WORK/calls" && source "$ROOT/tools/e2e/pg.sh" && pg_recreate_database postgres) 2>/dev/null; then
    echo "not ok - pg_recreate_database accepted postgres"
    FAILED=1
elif [[ -s "$WORK/calls" ]]; then
    echo "not ok - pg_recreate_database called psql for postgres"
    FAILED=1
else
    echo "ok - pg_recreate_database refuses postgres without calling psql"
fi

exit "$FAILED"
