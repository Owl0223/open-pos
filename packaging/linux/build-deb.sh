#!/usr/bin/env bash
# Build a .deb (Debian/Ubuntu/Raspberry Pi OS) and a portable .tar.gz on a Linux
# host for its native architecture. The package runs the server as a systemd
# service on port 80 under a dedicated `openpos` user, with data in
# /var/lib/open-pos.
#
# Usage: packaging/linux/build-deb.sh          (from the repo root, on Linux)
# From macOS or Windows, use packaging/linux/docker-build.sh instead.
set -euo pipefail

cd "$(dirname "$0")/../.."
ROOT="$PWD"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCH="$(dpkg --print-architecture)"
PKG="runicdevs-open-pos"
OUT="$ROOT/dist"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

echo "==> Building $PKG $VERSION ($ARCH)"
cargo build --release
BIN="${CARGO_TARGET_DIR:-target}/release/open-pos"
mkdir -p "$OUT"

D="$WORK/deb"
install -d "$D/DEBIAN" "$D/usr/bin" "$D/lib/systemd/system" "$D/usr/share/applications" \
  "$D/usr/share/icons/hicolor/512x512/apps" "$D/usr/share/doc/$PKG"
install -m 0755 "$BIN" "$D/usr/bin/open-pos"
install -m 0644 packaging/linux/open-pos.service "$D/lib/systemd/system/open-pos.service"
install -m 0644 packaging/icons/icon-1024.png "$D/usr/share/icons/hicolor/512x512/apps/$PKG.png"
install -m 0644 LICENSE "$D/usr/share/doc/$PKG/copyright"

cat > "$D/usr/share/applications/$PKG.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=RunicDevs Open POS
Comment=Open the point-of-sale register
Exec=open-pos --browse
Icon=runicdevs-open-pos
Categories=Office;Finance;
Terminal=false
EOF

SIZE="$(du -sk "$D" | cut -f1)"
cat > "$D/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Section: misc
Priority: optional
Architecture: $ARCH
Installed-Size: $SIZE
Depends: libc6 (>= 2.31), adduser
Recommends: xdg-utils
Suggests: cups-client
Maintainer: RunicDevs <hello@runicdevs.com>
Homepage: https://runicdevs.com
Description: Self-hosted point of sale for cafes, shops and supermarkets
 RunicDevs Open POS is a single-binary point-of-sale system: register with
 barcode scanning, payments, card terminals, receipt printers and cash drawers,
 inventory, refunds, shifts and reports. The web interface is served on port
 80 to any till, tablet or phone on the local network.
EOF

cat > "$D/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
if [ "$1" = "configure" ]; then
  if ! getent passwd openpos >/dev/null; then
    adduser --system --group --home /var/lib/open-pos --no-create-home --quiet openpos
  fi
  for g in lp dialout; do
    getent group "$g" >/dev/null && adduser --quiet openpos "$g" || true
  done
  install -d -o openpos -g openpos -m 0750 /var/lib/open-pos
  if [ -d /run/systemd/system ]; then
    systemctl daemon-reload
    systemctl enable open-pos.service >/dev/null 2>&1 || true
    systemctl restart open-pos.service || true
  fi
  echo "RunicDevs Open POS is running at http://localhost (Admin / PIN 1234)"
fi
exit 0
EOF

cat > "$D/DEBIAN/prerm" <<'EOF'
#!/bin/sh
set -e
if [ -d /run/systemd/system ] && [ "$1" = "remove" ]; then
  systemctl disable --now open-pos.service >/dev/null 2>&1 || true
fi
exit 0
EOF

cat > "$D/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
if [ -d /run/systemd/system ]; then systemctl daemon-reload || true; fi
# Sales data in /var/lib/open-pos is kept unless the package is purged.
if [ "$1" = "purge" ]; then
  rm -rf /var/lib/open-pos
  getent passwd openpos >/dev/null && deluser --quiet --system openpos || true
fi
exit 0
EOF
chmod 0755 "$D/DEBIAN/postinst" "$D/DEBIAN/prerm" "$D/DEBIAN/postrm"

dpkg-deb --root-owner-group --build "$D" "$OUT/${PKG}_${VERSION}_${ARCH}.deb"

TRIPLE="$(uname -m)-linux"
TARDIR="$WORK/open-pos-$VERSION-$TRIPLE"
mkdir -p "$TARDIR"
cp "$BIN" README.md LICENSE packaging/linux/open-pos.service "$TARDIR/"
tar -C "$WORK" -czf "$OUT/open-pos-$VERSION-$TRIPLE.tar.gz" "$(basename "$TARDIR")"

echo
ls -lh "$OUT"/*"$VERSION"*"$ARCH"* "$OUT"/*"$VERSION"*"$TRIPLE"*
