#!/bin/sh
set -eu

# Runs once when the PostgreSQL data directory is first initialized.
# Creates least-privilege login roles used by the application services.
: "${PT_DB_PASSWORD_WEB:?PT_DB_PASSWORD_WEB is required}"
: "${PT_DB_PASSWORD_SYNC:?PT_DB_PASSWORD_SYNC is required}"
: "${PT_DB_PASSWORD_PARSER:?PT_DB_PASSWORD_PARSER is required}"

psql -v ON_ERROR_STOP=1 \
  --username "$POSTGRES_USER" \
  --dbname "$POSTGRES_DB" \
  -v dbname="$POSTGRES_DB" \
  -v pw_web="$PT_DB_PASSWORD_WEB" \
  -v pw_sync="$PT_DB_PASSWORD_SYNC" \
  -v pw_parser="$PT_DB_PASSWORD_PARSER" <<'SQL'
REVOKE ALL ON SCHEMA public FROM PUBLIC;

CREATE ROLE pt_web LOGIN PASSWORD :'pw_web' NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION;
CREATE ROLE pt_sync LOGIN PASSWORD :'pw_sync' NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION;
CREATE ROLE pt_parser LOGIN PASSWORD :'pw_parser' NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION;

GRANT CONNECT ON DATABASE :"dbname" TO pt_web, pt_sync, pt_parser;
SQL
