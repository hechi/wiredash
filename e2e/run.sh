#!/usr/bin/env bash
# Starts the real WireDash + Headscale stack in Docker, joins real Tailscale devices to it,
# drives the UI with Playwright and writes the screenshots to ../reference.
#
# Usage: e2e/run.sh            run, keep the stack running afterwards
#        e2e/run.sh --down     run, then remove the stack, devices and volumes
# Needs: Docker with Compose. Uses ports 4817 (WireDash) and 4818 (Headscale).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
E2E="$ROOT/e2e"
PROJECT=wiredash-e2e
COMPOSE=(docker compose -p "$PROJECT" --env-file "$E2E/e2e.env" -f "$ROOT/docker-compose.yml")
PLAYWRIGHT_IMAGE=mcr.microsoft.com/playwright:v1.66.1-noble
TAILSCALE_IMAGE=tailscale/tailscale:v1.104.7

pw() { # run a command in the Playwright image on the host network, as the current user
  docker run --rm --network host --ipc=host --user "$(id -u):$(id -g)" -e HOME=/tmp \
    -v "$ROOT":/work -w /work/e2e "$PLAYWRIGHT_IMAGE" "$@"
}

cleanup_devices() {
  docker ps -aq --filter "label=wiredash-e2e=device" | xargs -r docker rm -f >/dev/null
}

if [ "${1:-}" = "--down" ]; then
  DOWN=1
else
  DOWN=0
fi

echo "==> Clean start"
cleanup_devices
"${COMPOSE[@]}" down -v --remove-orphans >/dev/null 2>&1 || true

echo "==> Build and start the stack"
"${COMPOSE[@]}" up -d --build --wait --wait-timeout 300

echo "==> Install Playwright dependencies"
[ -d "$E2E/node_modules" ] || pw npm ci --no-audit --no-fund

echo "==> Seed users, networks and clients"
pw npx playwright test --project=seed

echo "==> Join Tailscale devices"
LOGIN_SERVER="$(grep '^HEADSCALE_PUBLIC_URL=' "$E2E/e2e.env" | cut -d= -f2-)"
while IFS=$'\t' read -r name key extra; do
  [ -n "$name" ] || continue
  # Host network: the devices reach Headscale on the published port, like a real device would.
  # shellcheck disable=SC2086
  docker run -d --name "e2e-device-$name" --label wiredash-e2e=device --network host \
    -e TS_USERSPACE=true -e TS_STATE_DIR=/tmp/ts -e TS_HOSTNAME="$name" \
    -e TS_AUTHKEY="$key" -e TS_EXTRA_ARGS="--login-server=$LOGIN_SERVER --accept-routes $extra" \
    "$TAILSCALE_IMAGE" >/dev/null
  echo "    $name"
done <"$E2E/.tmp/devices.tsv"

echo "==> Capture screenshots"
rm -f "$ROOT"/reference/*.png
pw npx playwright test --project=screenshots

if [ "$DOWN" = 1 ]; then
  echo "==> Tear down"
  cleanup_devices
  "${COMPOSE[@]}" down -v --remove-orphans
fi
echo "==> Done: $(ls "$ROOT"/reference/*.png | wc -l) screenshots in reference/"
