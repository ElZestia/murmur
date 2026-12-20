#!/usr/bin/env bash
# Runs the Linux package job from .github/workflows/release.yml in Docker (ubuntu 22.04), so a
# failure shows up here before a push. Native arch (arm64 on Apple Silicon); first run is slow,
# later runs reuse the cargo cache volumes.
set -euo pipefail
cd "$(dirname "$0")/.."
docker run --rm -v "$PWD":/src:ro -v murmur-cargo:/root/.cargo -v murmur-rustup:/root/.rustup -v murmur-target:/work/target ubuntu:22.04 bash -euxc '
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq curl build-essential pkg-config libssl-dev rsync file libgtk-3-dev libxdo-dev libayatana-appindicator3-dev
[ -x /root/.cargo/bin/rustup ] || curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
export PATH=/root/.cargo/bin:$PATH
rustup default stable
rsync -a --exclude target --exclude dist --exclude .git /src/ /work/
cd /work
command -v cargo-packager >/dev/null || cargo install cargo-packager --locked
cargo test
cargo packager --release --formats deb
ls -la dist
'
