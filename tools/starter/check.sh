#!/usr/bin/env bash
# Install Rusty Register into a fresh Laravel for Rust starter by README.md's steps, then check the
# store it gives: the migrations, demo products and administrator the installer leaves, the product
# page, /api/version and /up, the published font license, and an order placed in the panel with
# Chromium while a worker runs the starter's database queue.
#
#   tools/starter/check.sh [directory]       # default storage/starter/shop
#
# The starter is the Laravel for Rust application that `laravel new --rust` downloads, at
# STARTER_REF of https://github.com/laravel/rust, or the application already in the directory when
# STARTER_GENERATED=1 (one `laravel new shop --rust` created). The script then applies README.md's
# steps: the dependency, the provider and seeders, the stack size, the web routes and channels,
# `rusty-register:publish` and `bagisto:install --no-interaction --demo-samples`. The core ships no
# payment method, so the starter also installs the test manual methods
# (tests/fixtures/addons/test-payments) in place of the cash on delivery and money transfer plugins:
# the panel order needs one.
#
# Env: POSTGRES_URL (default postgres://postgres@127.0.0.1:5432), STARTER_DATABASE (default
# rusty_register_starter, dropped and created), STARTER_PORT (default 8700), E2E_CHROMIUM.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APP="$(python3 -c 'from pathlib import Path; import sys; print(Path(sys.argv[1]).resolve())' "${1:-$ROOT/storage/starter/shop}")"
STARTER_REF="${STARTER_REF:-fbfe5334914f8dcb3808d6ca4233a80dc5bbc2a2}"
POSTGRES_URL="${POSTGRES_URL:-postgres://postgres@127.0.0.1:5432}"
DATABASE="${STARTER_DATABASE:-rusty_register_starter}"
PORT="${STARTER_PORT:-8700}"
URL="http://127.0.0.1:$PORT"
LOGS="$APP/storage/logs/starter-check"

[[ "$DATABASE" =~ ^rusty_register_starter[a-z0-9_]*$ ]] || {
    echo "refusing database '$DATABASE': the check only drops rusty_register_starter*" >&2
    exit 2
}

step() { echo "== $*"; }
fail() {
    echo "FAILED: $*" >&2
    exit 1
}

case "${STARTER_GENERATED:-0}" in
0)
    step "starter: laravel/rust at $STARTER_REF"
    # git clone accepts a new or empty destination and refuses an existing project.
    git clone -q --no-checkout --depth 1 https://github.com/laravel/rust "$APP"
    git -C "$APP" fetch -q --depth 1 origin "$STARTER_REF"
    git -C "$APP" checkout -q FETCH_HEAD
    cp "$APP/.env.example" "$APP/.env"
    ;;
1)
    [[ -f "$APP/Cargo.toml" && -f "$APP/src/routes/web.rs" && -f "$APP/.env" ]] ||
        fail "expected a generated Laravel for Rust starter in $APP"
    ;;
*) fail "STARTER_GENERATED must be 0 or 1" ;;
esac
mkdir -p "$LOGS"
cd "$APP"

step "configure the starter for the package and its test database"
python3 - "${STARTER_GENERATED:-0}" "$POSTGRES_URL/$DATABASE" <<'EOF'
import pathlib
import re
import sys

def edit(path, old, new):
    file = pathlib.Path(path)
    text = file.read_text()
    if new in text:
        return
    if old not in text:
        raise SystemExit(f"{path}: the starter has changed, {old!r} not found")
    file.write_text(text.replace(old, new, 1))

if sys.argv[1] == "0":
    edit("Cargo.toml", 'name = "laravel-rust-skeleton"', 'name = "shop"')

env_file = pathlib.Path(".env")
env, matches = re.subn(r"^DATABASE_URL=.*$", lambda _: "DATABASE_URL=" + sys.argv[2],
                       env_file.read_text(), flags=re.MULTILINE)
if matches != 1:
    raise SystemExit("expected exactly one DATABASE_URL in the starter's .env")
env_file.write_text(env)

edit("src/app.rs", "use crate::http", "use rusty_register::RustyRegisterServiceProvider;\n\nuse crate::http")
edit("src/app.rs", "    Application::configure()\n", """    Application::configure()
        .with_providers(|providers| {
            providers.add(RustyRegisterServiceProvider);
            providers.add(test_payments::TestPaymentsServiceProvider);
        })
        .with_seeders(|seeders, _| {
            seeders.discover("rusty_register");
        })
""")
edit("src/main.rs", "fn main() -> ExitCode {\n", """fn main() -> ExitCode {
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        // SAFETY: nothing else runs yet; the runtime and its threads start in `run()`.
        unsafe { std::env::set_var("RUST_MIN_STACK", "8388608") };
    }

""")
pathlib.Path("src/routes/web.rs").write_text("use laravel::prelude::*;\n\npub fn routes(_route: &mut Router) {}\n")
edit("src/routes/channels.rs", "async || true);\n", "async || true);\n\n    rusty_register::channels(channel);\n")
EOF

step "add the package and build"
cargo add --quiet rusty-register --path "$ROOT"
cargo add --quiet test-payments --path "$ROOT/tests/fixtures/addons/test-payments"
cargo build --quiet
BIN="${CARGO_TARGET_DIR:-$APP/target}/debug/$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)"

"$BIN" route:list >"$LOGS/routes.txt" 2>&1 || fail "the application's routes are invalid: $(head -3 "$LOGS/routes.txt")"
[[ "$(grep -c 'POST *\/broadcasting\/auth' "$LOGS/routes.txt")" -eq 1 ]] || fail "POST /broadcasting/auth is not registered once"
grep -qE '/\{fallback\} +rusty_register::' "$LOGS/routes.txt" || fail "the web fallback isn't the storefront's"

step "README 5: publish"
"$BIN" rusty-register:publish --no-interaction
[[ -f public/fonts/OFL.txt ]] || fail "public/fonts/OFL.txt wasn't published"

step "README 6: configure the database and install"
grep -q '^APP_KEY=.' .env || "$BIN" key:generate --no-interaction
psql "$POSTGRES_URL/postgres" -v ON_ERROR_STOP=1 -q -c "DROP DATABASE IF EXISTS \"$DATABASE\" WITH (FORCE)" \
    -c "CREATE DATABASE \"$DATABASE\" TEMPLATE template0 ENCODING 'UTF8' LOCALE_PROVIDER icu ICU_LOCALE 'pl-PL'"
"$BIN" bagisto:install --no-interaction --demo-samples >"$LOGS/install.log" 2>&1 || fail "bagisto:install, see $LOGS/install.log"

sql() { psql "$POSTGRES_URL/$DATABASE" -Atc "$1"; }
MIGRATIONS=$(sql "select count(*) from migrations")
PRODUCTS=$(sql "select count(*) from products")
ADMINS=$(sql "select count(*) from admins")
EXPECTED=$(($(ls database/migrations/*.rs | wc -l) + $(ls "$ROOT"/database/migrations/*.rs | wc -l)))
# Spatie registers these migrations from its crate, outside either application's migration directory.
for migration in 2026_11_30_000000_create_media_table 2026_12_01_000001_create_temporary_uploads; do
    [[ "$(sql "select count(*) from migrations where migration = '$migration'")" -eq 1 ]] || fail "missing $migration"
    EXPECTED=$((EXPECTED + 1))
done
echo "migrations $MIGRATIONS (expected $EXPECTED), products $PRODUCTS, administrators $ADMINS"
[[ "$MIGRATIONS" -eq "$EXPECTED" && "$PRODUCTS" -eq 143 && "$ADMINS" -eq 1 ]] || fail "unexpected install counts"

step "README 7: serve with a worker on the database queue"
grep -q '^QUEUE_CONNECTION=database' .env || fail "the starter's queue isn't the database queue"
"$BIN" serve --host 127.0.0.1 --port "$PORT" >"$LOGS/serve.log" 2>&1 &
SERVER=$!
"$BIN" queue:work >"$LOGS/worker.log" 2>&1 &
WORKER=$!
trap 'kill $SERVER $WORKER 2>/dev/null || true' EXIT
for _ in $(seq 120); do curl -fs -o /dev/null "$URL/up" && break; sleep 1; done

curl -fs "$URL/up" >/dev/null || fail "/up"
curl -fs "$URL/api/version" -o "$LOGS/version.json" && grep -q '"laravel"' "$LOGS/version.json" || fail "/api/version"
IFS='|' read -r SLUG NAME < <(sql "select url_key, name from product_flat where status and visible_individually and channel = 'default' and locale = 'en' order by id limit 1")
curl -fs "$URL/$SLUG" -o "$LOGS/product.html" && grep -qF "<title>$NAME" "$LOGS/product.html" \
    || fail "the product page /$SLUG doesn't show $NAME"
echo "product page /$SLUG shows $NAME"

step "order in Chromium"
BEFORE=$(sql "select coalesce(max(id), 0) from orders")
(cd "$ROOT/tests/e2e" && APP_URL="$URL" E2E_APP_ROOT="$APP" E2E_STATE_DIR="$LOGS/state" E2E_OUTPUT_DIR="$LOGS/test-results" \
    PLAYWRIGHT_JSON_OUTPUT_NAME="$LOGS/playwright.json" npx playwright test --config=admin/playwright.lean.config.ts \
    --reporter=list,json admin/tests/auth.spec.ts admin/tests/sales.spec.ts \
    --grep "should sign in with valid credentials|should place an order from the admin and list it as pending")
node "$ROOT/tools/e2e/report.mjs" check "$LOGS/playwright.json" starter || fail "the panel scenarios"

ORDER=$(sql "select o.increment_id || '|' || o.status || '|' || i.qty_ordered || '|' || i.name from orders o join order_items i on i.order_id = o.id where o.id > $BEFORE order by o.id")
echo "order: $ORDER"
[[ "$(wc -l <<<"$ORDER")" -eq 1 ]] && IFS='|' read -r NUMBER STATUS QTY ITEM <<<"$ORDER" \
    && [[ "$STATUS" == pending && "$QTY" -eq 1 && "$ITEM" == Simple* ]] || fail "the order isn't one pending item of quantity 1"
echo "starter check passed: order #$NUMBER, pending, quantity 1"
