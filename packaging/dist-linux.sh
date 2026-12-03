#!/bin/sh
# Builds dist/mstodo-VERSION-linux-x86_64.{tar.gz,pkg.tar.zst,deb} inside a Debian container.
# The binary is built once; the three packages are the same files in three wrappers.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p dist
docker run --rm --platform linux/amd64 -e VERSION="$version" -v "$PWD":/src -w /src \
  -v mstodo-dist-cargo:/usr/local/cargo/registry -v mstodo-dist-target:/target -e CARGO_TARGET_DIR=/target \
  rust:1-bookworm sh -ec '
apt-get update -qq
apt-get install -y -qq --no-install-recommends libwebkit2gtk-4.1-dev libgtk-3-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libvulkan-dev libfontconfig-dev libdbus-1-dev libssl-dev pkg-config zstd >/dev/null
cargo build --release --locked -p mstodo-ui -p mstodo-mcp
cargo test --release --locked -p mstodo-core -p mstodo-api -p mstodo-broker -p mstodo-ui -p mstodo-mcp

root=/tmp/root
install -Dm755 /target/release/mstodo $root/usr/bin/mstodo
install -Dm755 /target/release/mstodo-mcp $root/usr/bin/mstodo-mcp
install -Dm644 packaging/mstodo.desktop $root/usr/share/applications/mstodo.desktop
install -Dm644 crates/mstodo-ui/assets/mstodo.png $root/usr/share/icons/hicolor/512x512/apps/mstodo-rs.png
install -Dm644 LICENSE $root/usr/share/licenses/mstodo-rs/LICENSE
name=dist/mstodo-$VERSION-linux-x86_64
size=$(du -sk $root | cut -f1)

# tar.gz: the tree to unpack into /usr/local or /usr
tar -czf $name.tar.gz --owner=0 --group=0 -C $root .

# pacman package (a tar.zst with .PKGINFO)
cat > $root/.PKGINFO <<INFO
pkgname = mstodo-rs
pkgver = $VERSION-1
pkgdesc = Native Microsoft To Do client (GPUI)
url = https://github.com/brilyyy/mstodo-rs
builddate = $(date +%s)
size = ${size}000
arch = x86_64
license = MIT
depend = webkit2gtk-4.1
depend = gtk3
depend = vulkan-icd-loader
depend = libxkbcommon
depend = libxkbcommon-x11
depend = wayland
depend = fontconfig
INFO
tar --zstd -cf $name.pkg.tar.zst --owner=0 --group=0 -C $root .PKGINFO usr
rm $root/.PKGINFO

# deb
mkdir $root/DEBIAN
cat > $root/DEBIAN/control <<CTRL
Package: mstodo-rs
Version: $VERSION
Architecture: amd64
Maintainer: Brilyan <noreply@users.noreply.github.com>
Installed-Size: $size
Depends: libwebkit2gtk-4.1-0, libgtk-3-0, libvulkan1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libfontconfig1
Section: utils
Priority: optional
Homepage: https://github.com/brilyyy/mstodo-rs
Description: Native Microsoft To Do client (GPUI)
 Keyboard-driven desktop client for Microsoft To Do. Unofficial.
CTRL
dpkg-deb --root-owner-group -Zxz --build $root $name.deb >/dev/null
'
ls dist/mstodo-$version-linux-*
