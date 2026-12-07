#!/usr/bin/env bash
# Runs the sync migration + behaviour tests on a throwaway Postgres cluster (its own data dir and
# port), so no existing database is touched. Needs initdb/pg_ctl/psql on PATH (Postgres 15+).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/.." && pwd)"
work="$(mktemp -d)"
port="${PGTEST_PORT:-55439}"
cleanup() { pg_ctl -D "$work/data" -m immediate stop >/dev/null 2>&1 || true; rm -rf "$work"; }
trap cleanup EXIT

initdb -D "$work/data" -U postgres --auth=trust >/dev/null
pg_ctl -D "$work/data" -o "-p $port -k $work -c listen_addresses=''" -l "$work/pg.log" -w start >/dev/null
psql_run() { psql -h "$work" -p "$port" -U postgres -v ON_ERROR_STOP=1 -q "$@"; }

psql_run -d postgres -c "create database momentum_test"
psql_run -d momentum_test -f "$here/auth_stub.sql"
for m in "$root"/migrations/*.sql; do
  psql_run -d momentum_test -f "$m"
done
# Migrations must be re-runnable.
for m in "$root"/migrations/*.sql; do
  psql_run -d momentum_test -f "$m"
done
psql_run -d momentum_test -f "$here/apply_ops.test.sql"
