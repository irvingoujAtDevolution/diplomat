# IronVNC

A collection of Rust crates providing an implementation of the Virtual Network Computing Protocol.

## Crates

- `ironvnc` (root package): simply re-export `ironvnc-proto,` `ironvnc-session,` `ironvnc-graphics` and `ironvnc-input` for convenience,
- `ironvnc-proto` (`crates/proto`): packet encoding and decoding (no I/O, trivial to fuzz),
- `ironvnc-graphics` (`crates/graphics`): image processing primitives (no I/O, trivial to fuzz),
- `ironvnc-session` (`crates/session`): state machine to drive a complete VNC session (no I/O, not _too_ hard to fuzz),
- `ironvnc-input` (`crates/input`): utilities to manage and build input packets (no I/O),
- `ironvnc-session-async` (`crates/session-async`): provides `Future`s wrapping the session state machine conveniently,
- `ironvnc-cli` (`crates/cli`): basic CLI application for testing purposes,
- `ironvnc-wgpu` (`crates/wgpu`): basic GUI application using [WebGPU graphics API](https://www.w3.org/TR/webgpu/),
- `ironvnc-proto-generators` (`crates/proto-generators`): `proptest` generators for `ironvnc-proto` types,
- `ironvnc-session-generators` (`crates/session-generators`): `proptest` generators for `ironvnc-session` types,
- `ironvnc-web` (`crates/web`): WebAssembly high-level bindings targeting web browsers,
- and finally, `ironvnc-fuzz` (`fuzz`): fuzz targets for core crates.

## General design

- Avoid I/O wherever possible
- Dependency injection when runtime information is necessary in core crates (no system call such as `gethostname`)
- Keep non-portable code out of core crates
- Make crate `no_std`-compatible wherever possible
- Facilitate fuzzing
- In libraries, provide concrete error types either hand-crafted or using `thiserror` crate
- In binaries, use the convenient catch-all error type `anyhow::Error`
- Use the `bytes` crate for ergonomic and efficient packet encoding and decoding code
- Free-form automation a-la `make` following [`cargo xtask`](https://github.com/matklad/cargo-xtask) specification

## Specification compliance

A [report][report] displays the current compliance status with the [specification][spec].

The [duvet crate][duvet] is used to automatically generate this report.
`duvet` extract sections containing keywords (MUST, MUST NOT, SHOULD and so on) from the RFC and
tracks those via citations as comments in the code.
As such, when contributing, **the comments should be kept up-to-date with the code**.

From the [report][report], a citation may be created by clicking on a highlighted sentence from a section.

Citation types are:

- *Citation*: standard citation in the source code where the requirement is implemented.
- *Implication*: citation where the code is self-evident, and thus no test is required.
- *Test*: citation where the requirement is tested.
- *Exception*: citation marking that the requirement do not apply.
  Typically, server-side requirements do not apply to us.
  In such case, simply create the citation in TOML format and paste it in the [exceptions.toml][exceptions] file.
- *Todo*: citation marking that the requirement is not yet implemented.

You may manually add a requirement if duvet didn’t catch it. Simply follow the format of other requirements.

The [h3 crate][h3] is tracking its compliance with RFC in the same fashion.

Also, the [community version][rfbproto] of the specification may also be used as an up-to-date reference.
This version is documenting extensions quite extensively.

[duvet]: https://crates.io/crates/duvet
[spec]: https://www.rfc-editor.org/rfc/rfc6143.html
[report]: https://devolutions.github.io/IronVNC/compliance-report.html
[exceptions]: ./specs/rfc6143/exceptions.toml 
[rfbproto]: https://github.com/rfbproto/rfbproto
[h3]: https://github.com/hyperium/h3

## Continuous integration

We use GitHub action and our workflows simply run `cargo xtask`.
The expectation is that, if `cargo xtask ci` passes locally, the CI will be green as well.
