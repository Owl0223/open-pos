#!/usr/bin/env bash
# Build the Linux .deb from macOS/Windows using Docker. Debian 12 (glibc 2.36)
# keeps the binary compatible with Debian 12+, Ubuntu 22.04+ and Raspberry Pi OS.
#
# Usage: packaging/linux/docker-build.sh [amd64|arm64]   (default: arm64 on Apple silicon, else amd64)
set -euo pipefail
cd "$(dirname "$0")/../.."

ARCH="${1:-$( [[ "$(uname -m)" == "arm64" || "$(uname -m)" == "aarch64" ]] && echo arm64 || echo amd64 )}"

docker run --rm --platform "linux/$ARCH" \
  -v "$PWD":/src -w /src \
  -v open-pos-cargo-registry:/usr/local/cargo/registry \
  -e CARGO_TARGET_DIR="/src/target/linux-$ARCH" \
  rust:1-bookworm \
  packaging/linux/build-deb.sh
