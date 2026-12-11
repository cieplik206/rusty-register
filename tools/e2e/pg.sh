# PostgreSQL and the application directory for the Playwright scripts, sourced by e2e.sh and
# e2e-sharded.sh.
#
# Env: POSTGRES_URL, the server without a database (default postgres://$PGUSER@127.0.0.1:5432,
# PGUSER defaulting to postgres); PSQL, the client binary (default psql on the PATH).

POSTGRES_URL="${POSTGRES_URL:-postgres://${PGUSER:-postgres}@127.0.0.1:5432}"
PSQL="${PSQL:-psql}"

# The connection URL of one database on that server.
pg_url() {
    echo "$POSTGRES_URL/$1"
}

# psql on the server's maintenance database, stopping at the first error.
pg_sql() {
    "$PSQL" "$(pg_url postgres)" -v ON_ERROR_STOP=1 -q "$@"
}

# The runners drop, recreate and migrate only the databases they name themselves:
# `rusty_register_e2e` for a single run and `rusty_register_e2e_<suite>_s<i>` for a shard. Any other
# name is refused before psql runs, so a stray E2E_DATABASE can't wipe a database of its own.
pg_runner_database() {
    [[ "$1" =~ ^rusty_register_e2e(_(admin|shop|installer)_s[1-9][0-9]*)?$ ]] && return 0
    echo "refusing database '$1': the e2e runner only drops and recreates rusty_register_e2e or" \
        "rusty_register_e2e_<suite>_s<i>" >&2
    return 1
}

# Drop and create a database collated with ICU pl-PL, the collation the suites are verified with,
# whatever the cluster's own default is.
pg_recreate_database() {
    pg_runner_database "$1" || return 1
    pg_sql -c "DROP DATABASE IF EXISTS \"$1\" WITH (FORCE)" \
        -c "CREATE DATABASE \"$1\" TEMPLATE template0 ENCODING 'UTF8' LOCALE_PROVIDER icu ICU_LOCALE 'pl-PL'"
}

# The installer form's database settings for the same server, as `.env` lines.
pg_installer_env() {
    local rest=${POSTGRES_URL#postgres://} user host port
    user=${rest%%@*}
    rest=${rest#*@}
    host=${rest%%:*}
    port=${rest##*:}
    printf 'DB_CONNECTION=pgsql\nDB_HOST=%s\nDB_PORT=%s\nDB_USERNAME=%s\nDB_PASSWORD=\n' "$host" "$port" "$user"
}

# The installer migrates the database its form names: the form must name the runner's database on
# the runner's server. Values set in advance (INSTALLER_DB_*) that point elsewhere are refused.
pg_installer_target() {
    local database="$1" key value preset
    while IFS='=' read -r key value; do
        case "$key" in DB_USERNAME | DB_PASSWORD) continue ;; esac
        preset="INSTALLER_$key"
        if [[ -n "${!preset:-}" && "${!preset}" != "$value" ]]; then
            echo "refusing installer target: $preset=${!preset}, but the runner's server has $key=$value" >&2
            return 1
        fi
    done < <(pg_installer_env)
    if [[ -n "${INSTALLER_DB_DATABASE:-}" && "$INSTALLER_DB_DATABASE" != "$database" ]]; then
        echo "refusing installer target: INSTALLER_DB_DATABASE=$INSTALLER_DB_DATABASE, but the runner created $database" >&2
        return 1
    fi
}

# An application directory for the testbench binary ($E2E_BIN): CI's `.env` values, the storage
# directories, and the package's views, translations and assets published into it. With debug on,
# an error would render Laravel's debug page instead of the store's error page.
prepare_app() {
    local app="$1"
    rm -rf "$app" && mkdir -p "$app"/storage/{app/public,app/private,framework,logs}
    sed -e "s|^APP_ENV=.*|APP_ENV=local|" -e "s|^APP_DEBUG=.*|APP_DEBUG=false|" -e "s|^MAIL_MAILER=.*|MAIL_MAILER=log|" \
        "$ROOT/.env.example" >"$app/.env"
    cp "$ROOT/.env.example" "$app/.env.example"
    (cd "$app" && APP_BASE_PATH="$app" "$E2E_BIN" rusty-register:publish --no-interaction)
    # `.env.example` ships without a key, and sessions and cookies are encrypted.
    grep -q '^APP_KEY=.' "$app/.env" || (cd "$app" && APP_BASE_PATH="$app" "$E2E_BIN" key:generate --no-interaction)
}
