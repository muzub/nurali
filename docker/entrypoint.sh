#!/bin/sh
set -eu
umask 027

# Run pending migrations once before starting the HTTP server (default CMD).
# One-off commands (key:generate, migrate:status, db:seed, queue:work, ...) are
# executed as-is so they do not trigger an extra migration run.
# Set RUN_MIGRATIONS=false to skip the automatic migration on server start.
if [ "${RUN_MIGRATIONS:-true}" != "false" ]; then
    if [ "$#" -eq 1 ] && [ "$1" = "./nuralink" ]; then
        echo "Running database migrations..."
        ./nuralink migrate --force
    fi
fi

exec "$@"
