#!/usr/bin/env bash
set -euo pipefail

OUT_DIR="${1:-./dist-standalone}"
ARCHIVE_NAME="${2:-didvan-airgap-bundle.tar.gz}"
STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "$STAGE_DIR"' EXIT

mkdir -p "${STAGE_DIR}/bin" "${STAGE_DIR}/systemd" "${STAGE_DIR}/geofiles"

for bin in didvan-server didvan-agent didvan-backup didvan-migrate; do
  if [ -x "./target/release/${bin}" ]; then
    cp "./target/release/${bin}" "${STAGE_DIR}/bin/${bin}"
  elif [ -x "./target/debug/${bin}" ]; then
    cp "./target/debug/${bin}" "${STAGE_DIR}/bin/${bin}"
  fi
done

cp -f packaging/didvan "${STAGE_DIR}/bin/didvan"
cp -f packaging/didvan-node "${STAGE_DIR}/bin/didvan-node"
chmod +x "${STAGE_DIR}/bin/didvan" "${STAGE_DIR}/bin/didvan-node"

for unit in packaging/didvan.service packaging/didvan-agent.service packaging/didvan-backup.service packaging/didvan-ledger.service; do
  if [ -f "$unit" ]; then
    cp -f "$unit" "${STAGE_DIR}/systemd/"
  fi
done

cat >"${STAGE_DIR}/install-offline.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "$0")" && pwd)"
install -d /usr/local/bin /etc/didvan /var/lib/didvan /var/lib/zurvan/geofiles /etc/systemd/system
for f in "${ROOT_DIR}/bin/"*; do
  [ -f "$f" ] && install -m 0755 "$f" "/usr/local/bin/$(basename "$f")"
done
for u in "${ROOT_DIR}/systemd/"*.service; do
  [ -f "$u" ] && install -m 0644 "$u" "/etc/systemd/system/$(basename "$u")"
done
for g in "${ROOT_DIR}/geofiles/"*.dat; do
  [ -f "$g" ] && install -m 0644 "$g" "/var/lib/zurvan/geofiles/$(basename "$g")"
done
systemctl daemon-reload 2>/dev/null || true
printf "Didvan offline bundle installed cleanly.\n"
EOF
chmod +x "${STAGE_DIR}/install-offline.sh"

mkdir -p "$OUT_DIR"
tar -czf "${OUT_DIR}/${ARCHIVE_NAME}" -C "$STAGE_DIR" .
printf "Standalone air-gap bundle written to %s/%s\n" "$OUT_DIR" "$ARCHIVE_NAME"
