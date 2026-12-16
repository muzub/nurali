#!/usr/bin/env bash
# Registers the runner on first start, then runs it. Registration is kept in the runner-home
# volume, so restarts do not need a new token.
set -euo pipefail
cd /home/runner

if [ ! -f .runner ]; then
  : "${RUNNER_URL:?Set RUNNER_URL, for example https://github.com/muzub/nurali}"
  : "${RUNNER_TOKEN:?Set RUNNER_TOKEN to the registration token from Settings -> Actions -> Runners}"
  ./config.sh --unattended --replace \
    --url "$RUNNER_URL" \
    --token "$RUNNER_TOKEN" \
    --name "${RUNNER_NAME:-nuralink-feb}" \
    --labels "${RUNNER_LABELS:-nuralink}" \
    --work "${RUNNER_WORKDIR:-/home/feb/nuralink-runner/_work}"
fi

exec ./run.sh
