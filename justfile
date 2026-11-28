# mstodo-rs tasks. `just` lists them.

default:
    @just --list

# Run the native GPUI client (builds the token broker first)
native *args:
    cargo build -p mstodo-broker
    RUST_LOG=${RUST_LOG:-info} cargo run -p mstodo-ui -- {{args}}

# Format, clippy with warnings as errors, tests
check:
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test
    node --check crates/mstodo-broker/ui/broker.js

# Live check of the todob2 client on a throwaway list (close any running broker first)
smoke:
    cargo build -p mstodo-broker
    cargo run -p mstodo-api --example smoke

# Format the code
fmt:
    cargo fmt

# Release binary, as the package builds it
release:
    cargo build --release --locked -p mstodo-broker --features custom-protocol
    cargo build --release --locked -p mstodo-ui

# Re-render the PNG icons from crates/mstodo-broker/icons/mstodo-rs.svg
icons:
    rsvg-convert -w 512 -h 512 crates/mstodo-broker/icons/mstodo-rs.svg -o crates/mstodo-broker/icons/icon.png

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
