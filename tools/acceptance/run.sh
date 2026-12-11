#!/usr/bin/env bash
# The admin panel's acceptance run, on shops installed outside this repository the way a shop is
# installed: the package published into an application directory, PostgreSQL, production mode, no
# Vite server, a custom panel prefix and the two test add-ons (tests/fixtures/addons).
#
#     tools/acceptance/run.sh [fresh|upgrade|all]     (default: fresh)
#
# fresh    A new shop: publish, migrate, seed, register the Vue add-on in the shop's own
#          extensions entry, build it, then the acceptance spec (tests/e2e/acceptance), again with
#          a second palette (ADMIN_THEME), and the served-assets check.
# upgrade  A shop installed from ACCEPTANCE_BASE_REF, a git ref of the package before the port (the
#          MiniJinja panel), which the published history doesn't carry, with a customised
#          published file, upgraded in place: the new binary, `migrate`, `rusty-register:publish`
#          (keeps the shop's files), `rusty-register:publish --assets` (replaces the package's
#          builds), the add-ons; then the same checks, and that the customisation survived and no
#          core screen was copied into the shop.
#
# Env: ACCEPTANCE_WORK (where the shops go; default ~/rr-acceptance, must be outside the repository),
# ACCEPTANCE_PORT (8750), ACCEPTANCE_PREFIX (backoffice), ACCEPTANCE_PALETTE (forest),
# ACCEPTANCE_BASE_REF (the port's base, required by `upgrade` and `all`), POSTGRES_URL (postgres://postgres@127.0.0.1:5432),
# E2E_CHROMIUM (a Chromium for Playwright to launch).
#
# It builds the testbench binary with Cargo's `e2e` profile into target/e2e (the base's into
# $ACCEPTANCE_WORK/target) and copies it out, so it must not run while tools/e2e runs. Results: $ACCEPTANCE_WORK/report.txt, screenshots in
# $ACCEPTANCE_WORK/shots/<phase>.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PHASES="${1:-fresh}"
BASE_REF="${ACCEPTANCE_BASE_REF:-}"
if [[ "$PHASES" != fresh && -z "$BASE_REF" ]]; then
    echo "$PHASES needs ACCEPTANCE_BASE_REF: a git ref of the package before the admin panel's port" >&2
    exit 2
fi
WORK="${ACCEPTANCE_WORK:-$HOME/rr-acceptance}"
PORT="${ACCEPTANCE_PORT:-8750}"
PREFIX="${ACCEPTANCE_PREFIX:-backoffice}"
PALETTE="${ACCEPTANCE_PALETTE:-forest}"
PG="${POSTGRES_URL:-postgres://postgres@127.0.0.1:5432}"
URL="http://127.0.0.1:$PORT"
PSQL="${PSQL:-psql}"

# Resolve a not-yet-created directory on both macOS and Linux.
WORK="$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve())' "$WORK")"
case "$WORK/" in
"$ROOT"/*) echo "ACCEPTANCE_WORK must be outside the repository" >&2; exit 2 ;;
esac
mkdir -p "$WORK/bin" "$WORK/logs" "$WORK/shots"
REPORT="$WORK/report.txt"
: >"$REPORT"
FAILED=0

say() { echo "== $*" | tee -a "$REPORT"; }
check() { # check <description> <command...>: records PASS or FAIL
    local what="$1"; shift
    if "$@" >>"$WORK/logs/checks.log" 2>&1; then
        echo "PASS $what" | tee -a "$REPORT"
    else
        echo "FAIL $what (see $WORK/logs/checks.log)" | tee -a "$REPORT"
        FAILED=1
    fi
}

# -- binaries -----------------------------------------------------------------------------------

build_base() {
    [[ -x "$WORK/bin/base" ]] && return
    say "building the base ($BASE_REF) testbench"
    rm -rf "$WORK/base-src" && mkdir -p "$WORK/base-src"
    git -C "$ROOT" archive "$BASE_REF" | tar -x -C "$WORK/base-src"
    # A target directory of its own: Cargo names a path dependency's artifacts without its path, so
    # the base's `rusty-register` would replace the current one's in a shared directory.
    cargo build --quiet --profile e2e -p testbench --manifest-path "$WORK/base-src/Cargo.toml" \
        --target-dir "$WORK/target"
    cp "$WORK/target/e2e/testbench" "$WORK/bin/base"
}

build_current() {
    say "building the testbench with the add-ons"
    (cd "$ROOT" && cargo build --quiet --profile e2e -p testbench --features addons)
    cp "$ROOT/target/e2e/testbench" "$WORK/bin/current"
}

# -- one shop -----------------------------------------------------------------------------------

APP= DB= BIN= SERVER=

use_shop() { # use_shop <name>
    APP="$WORK/$1"
    DB="rr_acceptance_$1"
    export APP_BASE_PATH="$APP" DATABASE_URL="$PG/$DB" APP_URL="$URL"
    export QUEUE_CONNECTION=sync FILESYSTEM_DISK=public
}

run() { (cd "$APP" && "$BIN" "$@"); }

new_shop() { # new_shop <.env.example to start from>
    rm -rf "$APP" && mkdir -p "$APP"/storage/{app/public,app/private,framework,logs}
    sed -e "s|^APP_ENV=.*|APP_ENV=production|" -e "s|^APP_DEBUG=.*|APP_DEBUG=false|" \
        -e "s|^APP_URL=.*|APP_URL=$URL|" -e "s|^APP_ADMIN_URL=.*|APP_ADMIN_URL=$PREFIX|" \
        -e "s|^DATABASE_URL=.*|DATABASE_URL=$PG/$DB|" -e "s|^MAIL_MAILER=.*|MAIL_MAILER=log|" \
        "$1" >"$APP/.env"
    cp "$1" "$APP/.env.example"
    "$PSQL" "$PG/postgres" -q -c "DROP DATABASE IF EXISTS \"$DB\"" -c "CREATE DATABASE \"$DB\""
}

install_shop() {
    run rusty-register:publish --no-interaction
    grep -q '^APP_KEY=.' "$APP/.env" || run key:generate --no-interaction
    run migrate:fresh --force
    run bagisto:seed --demo-samples --no-interaction
    run indexer:index --mode=full
}

# The shop's side of the Vue add-on: its own extensions entry imports the published sources and
# registers them, then the shop builds its bundle. Nothing of the core's is copied.
add_extensions() {
    local entry="$APP/resources/js/admin-extensions.ts"
    grep -q "^import acmeNotes from" "$entry" || cat >>"$entry" <<'EOF'

import { registerSectionComponents } from '@rusty-register/admin'
import acmeNotes from './vendor/acme-notes'

registerSectionComponents(acmeNotes)
EOF
    (cd "$APP" && npm install --no-audit --no-fund --loglevel=error && npm run --silent build:admin-extensions) \
        >"$WORK/logs/$1-extensions.log" 2>&1
}

serve() { # serve [env assignments...]
    stop
    (cd "$APP" && exec env "$@" "$BIN" serve --host 127.0.0.1 --port "$PORT") >"$WORK/logs/server-$(basename "$APP").log" 2>&1 &
    SERVER=$!
    for _ in $(seq 1 120); do
        kill -0 "$SERVER" 2>/dev/null || { echo "the server exited; see $WORK/logs" >&2; exit 2; }
        [[ "$(curl -s -o /dev/null -w '%{http_code}' "$URL/$PREFIX/login")" == 200 ]] && return
        sleep 1
    done
    echo "the server did not answer on $URL" >&2
    exit 2
}

stop() {
    [[ -n "$SERVER" ]] || return 0
    kill "$SERVER" 2>/dev/null || true
    wait "$SERVER" 2>/dev/null || true
    SERVER=
}
trap stop EXIT

checksums() { # checksums <dir>: one line per JavaScript file, path-sorted
    (cd "$1" && find . -name '*.js' -type f -print0 | sort -z | xargs -0 sha256sum)
}

spec() { # spec <phase> [playwright args...]
    local phase="$1"; shift
    mkdir -p "$WORK/shots/$phase"
    (cd "$ROOT/tests/e2e" && ACCEPTANCE_URL="$URL" ACCEPTANCE_PREFIX="$PREFIX" ACCEPTANCE_APP_ROOT="$APP" \
        ACCEPTANCE_SEED="$APP/acceptance-seed.json" ACCEPTANCE_SHOTS="$WORK/shots/$phase" ACCEPTANCE_PHASE="$phase" \
        ACCEPTANCE_OUTPUT_DIR="$WORK/test-results/$phase" \
        npx playwright test --config=acceptance/playwright.config.ts "$@") 2>&1 | tee "$WORK/logs/spec-$phase.log"
    return "${PIPESTATUS[0]}"
}

spec_palette() { (export ADMIN_THEME="$PALETTE"; spec "$1-$PALETTE"); }

no_core_screens() { # the shop holds no copy of a core screen or the panel's sources
    ! find "$APP" -path "$APP/node_modules" -prune -o -path "$APP/resources/js/vendor" -prune -o \
        \( -name '*.vue' -o -path '*/resources/js/admin/*' -o -path '*/resources/js/pages/*' \) -print | grep -q .
}

checks() { # checks <phase>
    local phase="$1"
    check "$phase: every panel and extension asset is served" node "$ROOT/tools/acceptance/assets.mjs" "$APP" "$URL" "$PREFIX"
    check "$phase: the shop's panel build is the package's, byte for byte" \
        diff <(checksums "$ROOT/public/themes/admin/panel") <(checksums "$APP/public/themes/admin/panel")
    checksums "$APP/public/themes/admin/extensions" >"$WORK/logs/$phase-extensions-1.sha256"
    (cd "$APP" && npm run --silent build:admin-extensions) >>"$WORK/logs/$phase-extensions.log" 2>&1
    checksums "$APP/public/themes/admin/extensions" >"$WORK/logs/$phase-extensions-2.sha256"
    check "$phase: rebuilding the extensions bundle gives the same JavaScript" \
        diff "$WORK/logs/$phase-extensions-1.sha256" "$WORK/logs/$phase-extensions-2.sha256"
    check "$phase: no core screen or panel source in the shop" no_core_screens
    check "$phase: acceptance spec" spec "$phase"
    serve ADMIN_THEME="$PALETTE"
    check "$phase: acceptance spec, palette $PALETTE" spec_palette "$phase"
    serve
}

# -- phases -------------------------------------------------------------------------------------

fresh() {
    use_shop fresh
    BIN="$WORK/bin/current"
    say "fresh shop in $APP, panel at $URL/$PREFIX"
    new_shop "$ROOT/.env.example"
    install_shop >"$WORK/logs/fresh-install.log" 2>&1
    run acceptance:seed >"$APP/acceptance-seed.json"
    add_extensions fresh
    serve
    checks fresh
    stop
}

upgrade() {
    use_shop upgrade
    BIN="$WORK/bin/base"
    say "shop installed from $BASE_REF in $APP"
    new_shop "$WORK/base-src/.env.example"
    install_shop >"$WORK/logs/upgrade-install.log" 2>&1

    # The shop's customisation of a published file, which no publish may undo: its own wording of
    # an admin title, in the translation file the port adds new keys to.
    local custom="$APP/resources/lang/admin/en.json"
    node -e '
        const fs = require("fs"), file = process.argv[1], lines = JSON.parse(fs.readFileSync(file, "utf8"));
        lines.app.settings["data-transfer"].imports.index.title = "Our imports";
        fs.writeFileSync(file, JSON.stringify(lines, null, 4) + "\n");
    ' "$custom"

    say "upgrading in place to the current package"
    BIN="$WORK/bin/current"
    {
        run migrate --force
        run rusty-register:publish --no-interaction
        run rusty-register:publish --assets --no-interaction
        run indexer:index --mode=full
    } >"$WORK/logs/upgrade-update.log" 2>&1
    local line='const l = require(process.argv[1]); console.log(l.app.settings["data-transfer"].imports.index.title, "|", l.app.components.layouts.a11y?.["skip-to-content"])'
    check "upgrade: the customised line survived publish and publish --assets, and the new lines arrived" \
        test "$(node -e "$line" "$custom")" == "Our imports | Skip to content"
    run acceptance:seed >"$APP/acceptance-seed.json"
    add_extensions upgrade
    serve
    checks upgrade
    stop
}

case "$PHASES" in
fresh) build_current; fresh ;;
upgrade) build_base; build_current; upgrade ;;
all) build_base; build_current; fresh; upgrade ;;
*) echo "usage: $0 [fresh|upgrade|all]" >&2; exit 2 ;;
esac

say "done: $( ((FAILED)) && echo "some checks FAILED" || echo "every check passed"); report in $REPORT"
exit "$FAILED"
