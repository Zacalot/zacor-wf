# List available recipes
default:
    @just --list

# Build + install the wf wasm artifact into the zacor store. Requires
# `zacor` to be on PATH (install it from the zacor repo first).
install:
    cargo build --release --target wasm32-wasip1
    zacor install target/wasm32-wasip1/release/wf.wasm --force

# Build the wasm artifact
build-wasm:
    cargo build --release --target wasm32-wasip1

# Build the native release binary
build:
    cargo build --release

# Run all tests
test:
    cargo test

# Check everything compiles
check:
    cargo check
