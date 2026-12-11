#!/usr/bin/env bash
# The test database in a container: PostgreSQL 19 on 5432, with the ICU pl-PL collation the suites
# are verified with.
#
#   services.sh pull    fetch the image
#   services.sh start   run the database (starts dockerd first where it isn't running)
set -euo pipefail

POSTGRES_IMAGE=postgres:19
DATABASE=rusty_register_testing

ensure_docker() {
    docker info >/dev/null 2>&1 && return
    (dockerd >/var/log/dockerd.log 2>&1 &)
    for _ in $(seq 60); do
        docker info >/dev/null 2>&1 && return
        sleep 1
    done
    echo "dockerd did not start, see /var/log/dockerd.log" >&2
    exit 1
}

pull() {
    ensure_docker
    docker pull -q "$POSTGRES_IMAGE"
}

run() {
    local name=$1
    shift
    docker start "$name" >/dev/null 2>&1 || docker run -d --name "$name" "$@" >/dev/null
}

wait_until() {
    local what=$1
    shift
    for _ in $(seq 180); do
        "$@" >/dev/null 2>&1 && return
        sleep 1
    done
    echo "$what did not become ready" >&2
    exit 1
}

start() {
    ensure_docker

    # The test runner creates its per-thread copies from template1, so the cluster default must be
    # pl-PL.
    run rusty-register-postgres -p 127.0.0.1:5432:5432 --shm-size=1g \
        -e POSTGRES_HOST_AUTH_METHOD=trust \
        -e POSTGRES_INITDB_ARGS="--locale-provider=icu --icu-locale=pl-PL" \
        "$POSTGRES_IMAGE" -c max_connections=1000

    wait_until PostgreSQL docker exec rusty-register-postgres pg_isready -h 127.0.0.1 -U postgres

    docker exec rusty-register-postgres sh -c "psql -h 127.0.0.1 -U postgres -tAc \"SELECT 1 FROM pg_database WHERE datname = '$DATABASE'\" | grep -q 1 || createdb -h 127.0.0.1 -U postgres $DATABASE"

    cat <<EOF
The test database is running (tools/services.sh):
  PostgreSQL 19  postgres://postgres@127.0.0.1:5432/$DATABASE   (default from .env.testing)
CLI: docker exec -it rusty-register-postgres psql -U postgres
EOF
}

case "${1:-}" in
    pull) pull ;;
    start) start ;;
    *)
        echo "usage: $0 pull|start" >&2
        exit 2
        ;;
esac
