#!/bin/sh
# Installs the latest mstodo release on macOS (Apple Silicon) or Linux (x86_64):
#   curl -fsSL https://raw.githubusercontent.com/brilyyy/mstodo-rs/master/install.sh | sh
set -eu

repo=https://github.com/brilyyy/mstodo-rs

die() {
  echo "install.sh: $*" >&2
  exit 1
}

fetch() {
  echo "Downloading $1"
  curl -fL --progress-bar -o "$tmp/$1" "$repo/releases/download/v$version/$1"
}

as_root() {
  if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi
}

cleanup() {
  [ ! -d "$tmp/mnt" ] || hdiutil detach -quiet "$tmp/mnt" 2>/dev/null || true
  rm -rf "$tmp"
}

install_mac() {
  ! pgrep -x mstodo >/dev/null || die "mstodo is running: quit it, then run this again"
  file=mstodo-$version-macos-arm64.dmg
  fetch "$file"
  mkdir "$tmp/mnt"
  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$tmp/mnt" "$tmp/$file"
  app=/Applications/mstodo.app
  # Copy and check first, so a failure leaves the installed app alone.
  rm -rf "$app.new"
  ditto "$tmp/mnt/mstodo.app" "$app.new"
  codesign --verify --deep "$app.new"
  rm -rf "$app"
  mv "$app.new" "$app"
  echo "Installed $app"
  mcp=$app/Contents/MacOS/mstodo-mcp
}

install_linux() {
  name=mstodo-$version-linux-x86_64
  mcp=/usr/bin/mstodo-mcp
  if command -v pacman >/dev/null; then
    fetch "$name.pkg.tar.zst"
    as_root pacman -U --noconfirm "$tmp/$name.pkg.tar.zst"
  elif command -v apt-get >/dev/null; then
    fetch "$name.deb"
    as_root apt-get install -y "$tmp/$name.deb"
  else
    fetch "$name.tar.gz"
    as_root tar -xzf "$tmp/$name.tar.gz" -C /usr/local --strip-components=2 --no-same-owner
    mcp=/usr/local/bin/mstodo-mcp
    echo "Installed to /usr/local. Install these yourself: webkit2gtk-4.1, gtk3, a Vulkan loader,"
    echo "libxkbcommon, libxkbcommon-x11, wayland, fontconfig."
  fi
}

main() {
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) install=install_mac ;;
    Linux-x86_64) install=install_linux ;;
    *) die "no release for $(uname -s) $(uname -m); build from source: $repo" ;;
  esac
  # The redirect names the latest tag, without the API's rate limit.
  latest=$(curl -fsSLI -o /dev/null -w '%{url_effective}' "$repo/releases/latest")
  case $latest in
    */tag/v*) version=${latest##*/tag/v} ;;
    *) die "no release found at $repo/releases" ;;
  esac
  tmp=$(mktemp -d)
  # apt reads the package as its own user.
  chmod 755 "$tmp"
  trap cleanup EXIT
  trap 'exit 1' INT TERM
  "$install"
  echo "mstodo $version is installed."
  # Releases before 0.5.0 have no MCP server.
  [ ! -x "$mcp" ] || echo "For AI agents (MCP): claude mcp add mstodo -- $mcp"
}

# Last line, so a cut-off download runs nothing.
main "$@"
