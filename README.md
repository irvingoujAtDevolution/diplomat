# IronVNC

A collection of Rust crates providing an implementation of the Virtual Network Computing Protocol.

## Crates

- `ironvnc` (root package): simply re-export ironvnc-proto, ironvnc-session, ironvnc-graphics and ironvnc-input for convenience,
- `ironvnc-proto` (crates/proto): packet encoding and decoding (no I/O, trivial to fuzz),
- `ironvnc-graphics` (crates/graphics): image processing primitives (no I/O, trivial to fuzz),
- `ironvnc-session` (crates/session): state machine to drive a complete VNC session (no I/O),
- `ironvnc-input` (crates/input): utilities to manage and build input packets (no I/O),
- `ironvnc-session-async` (crates/session-async): provides `Future`s wrapping the session state machine conveniently,
- `ironvnc-cli` (crates/cli): basic CLI application for testing purposes,
- `ironvnc-wgpu` (crates/wgpu): basic GUI application using [WebGPU graphics API](https://www.w3.org/TR/webgpu/),
- `ironvnc-proto-generators` (crates/proto-generators): proptest generators for ironvnc-proto types,
- and finally, `ironvnc-web` (ffi/web): WebAssembly high-level bindings targeting web browsers.

## General design

- Avoid I/O wherever possible
- Dependency injection when runtime information is necessary in core crates (no system call such as gethostname)
- Keep non-portable code out of core crates
- Make crate `no_std`-compatible wherever possible
- Facilitate fuzzing
- Provide concrete error types using `thiserror` crate in libraries
- Use a convenient catch-all error type using `anyhow` crate in binaries
- Use the `bytes` crate for ergonomic and efficient packet encoding and decoding code
- Free-form automation a-la `make` following [`cargo xtask`](https://github.com/matklad/cargo-xtask) specification

## Continuous integration

We use GitHub action and our workflows simply run `cargo xtask`.
The expectation is that, if `cargo xtask ci` passes locally, the CI will be green as well.

