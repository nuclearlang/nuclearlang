#!/bin/sh
# The interpreter on real servers of PostgreSQL, MySQL and MariaDB (Docker), each with TLS and a certificate of
# an authority made here:
#   - the 18 tests of the backend example store_api, as tests/backend.rs runs them on SQLite;
#   - every way of encrypting a connection (`sslmode`), with what must be refused, and a user that must show a
#     certificate (`sslcert`, `sslkey`);
#   - the migrations and two transactions that lock each other (tests/database.rs);
#   - the Redis cache, plain and over TLS (tests/cache.rs);
#   - the app served (`nuc run`) under requests in parallel, and the connections its pool opened.
# `db-check.sh postgres` runs only that one. One `ok` / `FAIL` line per database and stage; exits 1 if any failed.
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
project="$root/nuclear-synapsis-framework/platforms/backend/examples/examples-backend/store_api"
nuc="$root/target/debug/nuc"
databases=${*:-postgres mysql mariadb redis}
prefix="nuc-db-check-$$"
work=$(mktemp -d)
failed=0
app=

cleanup() {
  [ -n "$app" ] && kill "$app" 2>/dev/null
  for database in $databases redis; do docker rm -f "$prefix-$database" >/dev/null 2>&1; done
  rm -rf "$work"
}
trap cleanup EXIT INT TERM

report() { # report ok|FAIL database stage detail
  echo "$1  $2: $3${4:+: $4}"
  [ "$1" = ok ] || failed=1
}

(cd "$root" && cargo build -q -p nuclear-interpreter) || exit 1

# an authority and the certificate of a server at 127.0.0.1, for two days
certs="$work/certs"
mkdir -p "$certs"
(
  cd "$certs" || exit 1
  openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -subj "/CN=nuc check authority" -days 2 2>/dev/null
  openssl req -newkey rsa:2048 -nodes -keyout server.key -out server.csr -subj "/CN=nuc-db-check" 2>/dev/null
  printf 'subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\n' > server.ext
  openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out server.pem -days 2 -extfile server.ext 2>/dev/null
  # the app's own certificate, for the user of each server that must show one
  openssl req -newkey rsa:2048 -nodes -keyout client.key -out client.csr -subj "/CN=needscert" 2>/dev/null
  openssl x509 -req -in client.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out client.pem -days 2 2>/dev/null
  chmod 644 server.key
  mkdir init-postgres init-mysql
  cat > init-postgres/needscert.sh <<'INIT'
psql -U postgres -c "CREATE ROLE needscert LOGIN SUPERUSER PASSWORD 'nuclear'"
sed -i '1i hostssl all needscert all scram-sha-256 clientcert=verify-ca' "$PGDATA/pg_hba.conf"
INIT
  echo "CREATE USER 'needscert'@'%' IDENTIFIED BY 'nuclear' REQUIRE X509; GRANT ALL ON *.* TO 'needscert'@'%';" > init-mysql/needscert.sql
) || { echo "FAIL  the certificates were not made"; exit 1; }
ca="$certs/ca.pem"

# tests <database> <stage> <address> <pass|refused> <what the run must say>
tests() {
  out=$(NUC_TEST_DATABASE="$3" "$nuc" test "$project" 2>&1)
  status=$?
  total=$(echo "$out" | tail -1)
  case $4 in
    pass)
      if [ $status -eq 0 ] && echo "$out" | grep -q "$5"; then report ok "$1" "$2" "$total, $(echo "$out" | grep '^database:' | sed 's/^database: [A-Za-z]*, //')"
      else report FAIL "$1" "$2" "$total"; echo "$out" | grep '^FAIL\|^database' | head -3 | cut -c1-240 | sed 's/^/      /'; fi ;;
    refused)
      if [ $status -ne 0 ] && echo "$out" | grep -qi "$5"; then report ok "$1" "$2" "refused, as it must be"
      else report FAIL "$1" "$2" "it was not refused for '$5'"; echo "$out" | head -3 | cut -c1-240 | sed 's/^/      /'; fi ;;
  esac
}

# the cache: a Redis with a password, plain and over TLS (tests/cache.rs)
cache() { # cache <stage> <address>
  if out=$(cd "$root" && NUC_REDIS="$2" cargo test -q -p nuclear-interpreter --test cache 2>&1); then report ok redis "$1" "kept, found, forgotten"
  else report FAIL redis "$1" "tests/cache.rs"; echo "$out" | grep -v '^$' | head -8 | cut -c1-300 | sed 's/^/      /'; fi
}
if [ -z "$*" ] || echo " $* " | grep -q ' redis '; then
  docker run -d --name "$prefix-redis" -p 127.0.0.1::6379 -p 127.0.0.1::6380 -v "$certs:/certs:ro" redis:7-alpine \
    redis-server --requirepass nuclear --tls-port 6380 --tls-cert-file /certs/server.pem --tls-key-file /certs/server.key \
    --tls-ca-cert-file /certs/ca.pem --tls-auth-clients no >/dev/null
  tries=0
  until docker exec "$prefix-redis" redis-cli -a nuclear --no-auth-warning ping 2>/dev/null | grep -q PONG; do
    tries=$((tries + 1)); [ "$tries" -gt 60 ] && break; sleep 0.5
  done
  plain=$(docker port "$prefix-redis" 6379/tcp | sed 's/.*://')
  secure=$(docker port "$prefix-redis" 6380/tcp | sed 's/.*://')
  cache "the cache, not encrypted" "redis://:nuclear@127.0.0.1:$plain/1"
  cache "the cache over TLS, the server's certificate checked" "rediss://:nuclear@127.0.0.1:$secure?sslrootcert=$ca"
  if out=$(cd "$root" && NUC_REDIS="rediss://:nuclear@127.0.0.1:$secure" cargo test -q -p nuclear-interpreter --test cache 2>&1); then
    report FAIL redis "the cache over TLS without its authority" "it was not refused"
  else report ok redis "the cache over TLS without its authority" "refused, as it must be"; fi
  docker rm -f "$prefix-redis" >/dev/null 2>&1
fi
databases=$(echo "$databases" | sed 's/redis//')

for database in $databases; do
  name="$prefix-$database"
  # published twice: at 127.0.0.1, the address the certificate names, and at 127.0.0.2, one it does not
  case $database in
    postgres)
      port=5432 user=postgres base=postgres
      docker run -d --name "$name" -p 127.0.0.1::5432 -p 127.0.0.2::5432 --tmpfs /var/lib/postgresql/data -v "$certs:/certs:ro" \
        -v "$certs/init-postgres:/docker-entrypoint-initdb.d:ro" \
        -e POSTGRES_PASSWORD=nuclear --health-cmd 'pg_isready -h 127.0.0.1 -U postgres' --health-interval 1s --health-retries 120 \
        --entrypoint sh postgres:16-alpine -c 'cp /certs/server.pem /certs/server.key /tmp/ && chown postgres /tmp/server.* && chmod 600 /tmp/server.key && exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/server.pem -c ssl_key_file=/tmp/server.key -c ssl_ca_file=/certs/ca.pem' >/dev/null ;;
    mysql)
      port=3306 user=root base=store
      docker run -d --name "$name" -p 127.0.0.1::3306 -p 127.0.0.2::3306 --tmpfs /var/lib/mysql -v "$certs:/certs:ro" \
        -v "$certs/init-mysql:/docker-entrypoint-initdb.d:ro" \
        -e MYSQL_ROOT_PASSWORD=nuclear -e MYSQL_DATABASE=store \
        --health-cmd 'mysqladmin ping -h 127.0.0.1 -uroot -pnuclear --silent' --health-interval 1s --health-retries 120 \
        mysql:8.0 --ssl-ca=/certs/ca.pem --ssl-cert=/certs/server.pem --ssl-key=/certs/server.key >/dev/null ;;
    mariadb)
      port=3306 user=root base=store
      docker run -d --name "$name" -p 127.0.0.1::3306 -p 127.0.0.2::3306 --tmpfs /var/lib/mysql -v "$certs:/certs:ro" \
        -v "$certs/init-mysql:/docker-entrypoint-initdb.d:ro" \
        -e MARIADB_ROOT_PASSWORD=nuclear -e MARIADB_DATABASE=store \
        --health-cmd 'healthcheck.sh --connect --innodb_initialized' --health-interval 1s --health-retries 120 \
        mariadb:11 --ssl-ca=/certs/ca.pem --ssl-cert=/certs/server.pem --ssl-key=/certs/server.key >/dev/null ;;
    *) echo "usage: db-check.sh [postgres|mysql|mariadb|redis]..." >&2; exit 2 ;;
  esac
  tries=0
  until [ "$(docker inspect -f '{{.State.Health.Status}}' "$name" 2>/dev/null)" = healthy ]; do
    tries=$((tries + 1))
    [ "$tries" -gt 120 ] && { report FAIL "$database" start "the server did not start"; continue 2; }
    sleep 1
  done
  # the image of MySQL answers its health check before its last restart
  sleep 4
  named=$(docker port "$name" "$port/tcp" | grep '^127.0.0.1:' | sed 's/.*://')
  other=$(docker port "$name" "$port/tcp" | grep '^127.0.0.2:' | sed 's/.*://')
  at="$database://$user:nuclear@127.0.0.1:$named/$base"
  elsewhere="$database://$user:nuclear@127.0.0.2:$other/$base"

  tests "$database" "not encrypted (sslmode=disable)" "$at?sslmode=disable" pass 'not encrypted'
  tests "$database" "encrypted by default (prefer)" "$at" pass 'TLSv1\.[23]'
  tests "$database" "sslmode=require" "$at?sslmode=require" pass 'TLSv1\.[23]'
  tests "$database" "sslmode=verify-full with its authority" "$at?sslmode=verify-full&sslrootcert=$ca" pass 'TLSv1\.[23]'
  tests "$database" "sslmode=verify-full without its authority" "$at?sslmode=verify-full" refused 'certificate\|UnknownIssuer'
  tests "$database" "sslmode=verify-full at another address" "$elsewhere?sslmode=verify-full&sslrootcert=$ca" refused 'certificate\|NotValidForName'
  tests "$database" "sslmode=verify-ca at another address" "$elsewhere?sslmode=verify-ca&sslrootcert=$ca" pass 'TLSv1\.[23]'

  shown="$database://needscert:nuclear@127.0.0.1:$named/$base?sslmode=verify-full&sslrootcert=$ca"
  tests "$database" "a user that must show a certificate, with it (sslcert, sslkey)" "$shown&sslcert=$certs/client.pem&sslkey=$certs/client.key" pass 'TLSv1\.[23]'
  tests "$database" "a user that must show a certificate, without it" "$shown" refused 'failed\|denied\|certificate'

  # the migrations (made, renamed, reverted, the rows kept) and two transactions that collide (tests/database.rs)
  if out=$(cd "$root" && NUC_DATABASE="$at?sslmode=verify-full&sslrootcert=$ca" cargo test -q -p nuclear-interpreter --test database 2>&1); then
    report ok "$database" "migrations, and a transaction refused runs again" "tests/database.rs"
  else
    report FAIL "$database" "migrations, and a transaction refused runs again" "tests/database.rs"; echo "$out" | grep -v '^$' | head -14 | cut -c1-300 | sed 's/^/      /'
  fi

  # the app served on this database: 40 requests, 16 at a time, a pool of 4 connections
  copy="$work/app-$database"
  cp -r "$project" "$copy" && rm -rf "$copy/build"
  case $database in
    postgres) connection='Postgres(url = env("DATABASE_URL"), createTables = true)' ;;
    mysql) connection='MySQL(url = env("DATABASE_URL"), createTables = true)' ;;
    mariadb) connection='MariaDB(url = env("DATABASE_URL"), createTables = true)' ;;
  esac
  sed -i "s|^    SQLite(.*|    $connection,|" "$copy/config/project_config.nuc"
  DATABASE_URL="$at?sslmode=verify-full&sslrootcert=$ca&pool=4" "$nuc" run "$copy" --port 0 > "$work/app.out" 2> "$work/app.err" &
  app=$!
  tries=0
  until grep -q '^listening' "$work/app.out" 2>/dev/null; do
    tries=$((tries + 1))
    [ "$tries" -gt 50 ] && break
    sleep 0.2
  done
  http=$(sed -n 's/^listening on //p' "$work/app.out")
  if [ -z "$http" ]; then
    report FAIL "$database" "the app served" "$(head -2 "$work/app.err" | cut -c1-200)"
  else
    created=$(seq 1 40 | xargs -P 16 -I{} curl -s -o /dev/null -w '%{http_code}\n' -X POST -H 'content-type: application/json' \
      -d "{\"email\":\"load{}-$$@example.com\",\"name\":\"load {}\"}" "$http/customers" | grep -c '^201$')
    case $database in
      postgres) open=$(docker exec "$name" psql -U postgres -Atc "SELECT count(*) FROM pg_stat_activity WHERE datname = 'postgres' AND backend_type = 'client backend' AND pid <> pg_backend_pid()") ;;
      mysql) open=$(docker exec "$name" mysql -uroot -pnuclear -Nse "SELECT count(*) FROM information_schema.processlist WHERE db = 'store' AND id <> connection_id()" 2>/dev/null) ;;
      mariadb) open=$(docker exec "$name" mariadb -uroot -pnuclear -Nse "SELECT count(*) FROM information_schema.processlist WHERE db = 'store' AND id <> connection_id()") ;;
    esac
    stored=$(curl -s "$http/customers/page?page=1&size=100" | grep -o "load[0-9]*-$$@example.com" | sort -u | wc -l)
    if [ "$created" = 40 ] && [ "$stored" = 40 ] && [ "${open:-0}" -ge 2 ] && [ "${open:-0}" -le 4 ]; then
      report ok "$database" "the app served, 40 requests in parallel" "40 created and stored, $open connections of a pool of 4, $(sed 's/^database: [A-Za-z]*, //' "$work/app.err" | head -1)"
    else
      report FAIL "$database" "the app served, 40 requests in parallel" "$created created, $stored stored, ${open:-?} connections"
      head -3 "$work/app.err" | cut -c1-240 | sed 's/^/      /'
    fi
  fi
  kill "$app" 2>/dev/null; wait "$app" 2>/dev/null; app=
  docker rm -f "$name" >/dev/null 2>&1
done
exit $failed
