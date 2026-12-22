#!/bin/sh
# Runs the tests of the backend example store_api with the interpreter on real servers of PostgreSQL, MySQL and
# MariaDB (Docker), as tests/backend.rs runs them on SQLite. `db-check.sh postgres` runs only that one.
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
project="$root/nuclear-synapsis-framework/platforms/backend/examples/examples-backend/store_api"
databases=${*:-postgres mysql mariadb}
prefix="nuc-db-check-$$"
failed=0

cleanup() {
  for database in $databases; do docker rm -f "$prefix-$database" >/dev/null 2>&1; done
}
trap cleanup EXIT INT TERM

(cd "$root" && cargo build -q -p nuclear-interpreter) || exit 1

for database in $databases; do
  name="$prefix-$database"
  case $database in
    postgres) docker run -d --name "$name" -p 127.0.0.1::5432 --tmpfs /var/lib/postgresql/data -e POSTGRES_PASSWORD=nuclear \
        --health-cmd 'pg_isready -h 127.0.0.1 -U postgres' --health-interval 1s --health-retries 120 postgres:16-alpine >/dev/null
      port=5432 url='postgres://postgres:nuclear@127.0.0.1:PORT/postgres' ;;
    mysql) docker run -d --name "$name" -p 127.0.0.1::3306 --tmpfs /var/lib/mysql -e MYSQL_ROOT_PASSWORD=nuclear -e MYSQL_DATABASE=store \
        --health-cmd 'mysqladmin ping -h 127.0.0.1 -uroot -pnuclear --silent' --health-interval 1s --health-retries 120 mysql:8.0 >/dev/null
      port=3306 url='mysql://root:nuclear@127.0.0.1:PORT/store' ;;
    mariadb) docker run -d --name "$name" -p 127.0.0.1::3306 --tmpfs /var/lib/mysql -e MARIADB_ROOT_PASSWORD=nuclear -e MARIADB_DATABASE=store \
        --health-cmd 'healthcheck.sh --connect --innodb_initialized' --health-interval 1s --health-retries 120 mariadb:11 >/dev/null
      port=3306 url='mariadb://root:nuclear@127.0.0.1:PORT/store' ;;
    *) echo "usage: db-check.sh [postgres|mysql|mariadb]..." >&2; exit 2 ;;
  esac
  tries=0
  until [ "$(docker inspect -f '{{.State.Health.Status}}' "$name" 2>/dev/null)" = healthy ]; do
    tries=$((tries + 1))
    [ "$tries" -gt 120 ] && { echo "FAIL  $database: the server did not start"; failed=1; continue 2; }
    sleep 1
  done
  # the image of MySQL answers its health check before its last restart: wait for the published port
  sleep 3
  host_port=$(docker port "$name" "$port/tcp" | head -1 | sed 's/.*://')
  out=$(NUC_TEST_DATABASE=$(echo "$url" | sed "s/PORT/$host_port/") "$root/target/debug/nuc" test "$project" 2>&1)
  if [ $? -eq 0 ]; then
    echo "ok    $database: $(echo "$out" | tail -1)"
  else
    failed=1
    echo "FAIL  $database: $(echo "$out" | tail -1)"
    echo "$out" | grep '^FAIL' | sed 's/^/      /'
  fi
done
exit $failed
