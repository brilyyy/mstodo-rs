# mstodo-rs tasks. `just` lists them.

default:
    @just --list

# Run the app (Rune)
run *args:
    RUST_LOG=${RUST_LOG:-info} cargo run -p mstodo-ui -- {{args}}

# Format, clippy with warnings as errors, tests
check:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test
    node --check crates/mstodo-broker/ui/broker.js

# Live check of the todob2 client on a throwaway list (Linux; close mstodo first)
smoke:
    cargo run -p mstodo-broker --example smoke

# Format the code
fmt:
    cargo fmt

# Release binary, as the package builds it
release:
    cargo build --release --locked -p mstodo-ui

# Release packages into dist/: `just dist mac` (dmg, run on a Mac), `just dist linux` (tar.gz, pkg.tar.zst, deb; needs Docker)
dist target:
    packaging/dist-{{target}}.sh

# Windows zip into dist/ (run on Windows, PowerShell 7)
dist-windows:
    pwsh packaging/dist-windows.ps1

# Build the Arch package (packaging/arch/*.pkg.tar.zst)
package:
    cd packaging/arch && makepkg -f

# Build and install the Arch package (asks for sudo)
install:
    cd packaging/arch && makepkg -fsi

# Remove the installed package
uninstall:
    sudo pacman -R mstodo-rs

# Remove build output and makepkg leftovers
clean:
    cargo clean
    rm -rf packaging/arch/src packaging/arch/pkg packaging/arch/*.pkg.tar.*

# Render a Rune scene headless to target/snap/<scene>.png (`just snap detail --size 1200x800`)
snap scene="default" *args:
    mkdir -p target/snap
    cargo run -q -p mstodo-ui -- --scene {{scene}} --snap target/snap/{{scene}}.png {{args}}
