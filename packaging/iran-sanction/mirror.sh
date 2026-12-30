#!/usr/bin/env bash
set -euo pipefail

DRY_RUN="${DRY_RUN:-false}"
MIRRORS=(
  "https://docker.arvancloud.ir"
  "https://docker.hamdocker.ir"
  "https://docker.iranserver.com"
  "https://docker.mobinhost.com"
  "https://registry.iut.ac.ir"
)

BEST_MIRROR=""
BEST_MS=999999

for mirror in "${MIRRORS[@]}"; do
  if [ "$DRY_RUN" = "true" ]; then
    printf "CHECK %s (dry-run)\n" "$mirror"
    if [ -z "$BEST_MIRROR" ]; then
      BEST_MIRROR="$mirror"
      BEST_MS=10
    fi
    continue
  fi
  start_ns="$(date +%s%N)"
  if curl -fsS --max-time 4 -o /dev/null "${mirror}/v2/" 2>/dev/null || curl -fsS --max-time 4 -o /dev/null "$mirror" 2>/dev/null; then
    end_ns="$(date +%s%N)"
    ms="$(( (end_ns - start_ns) / 1000000 ))"
    printf "OK %s (%sms)\n" "$mirror" "$ms"
    if [ "$ms" -lt "$BEST_MS" ]; then
      BEST_MS="$ms"
      BEST_MIRROR="$mirror"
    fi
  else
    printf "FAIL %s\n" "$mirror"
  fi
done

if [ -z "$BEST_MIRROR" ]; then
  printf "No reachable Iranian mirror found.\n" >&2
  exit 1
fi

printf "SELECTED %s (%sms)\n" "$BEST_MIRROR" "$BEST_MS"

if [ "$DRY_RUN" = "true" ]; then
  printf "DRY_RUN=true would write /etc/docker/daemon.json with registry-mirrors: [\"%s\"]\n" "$BEST_MIRROR"
  exit 0
fi

mkdir -p /etc/docker
cat >/etc/docker/daemon.json <<EOF
{
  "registry-mirrors": ["${BEST_MIRROR}"]
}
EOF
systemctl reload docker 2>/dev/null || systemctl restart docker 2>/dev/null || true
printf "Configured Docker mirror: %s\n" "$BEST_MIRROR"
