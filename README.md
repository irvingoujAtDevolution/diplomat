# IronVNC

A collection of Rust crates providing an implementation of the Virtual Network Computing Protocol.

## General design

- Avoid I/O wherever possible
- Dependency injection when runtime information is necessary in core crates (no system call such as `gethostname`)
- Keep non-portable code out of core crates
- Make crate `no_std`-compatible wherever possible
- Facilitate fuzzing
- In libraries, provide concrete error types either hand-crafted or using `thiserror` crate
- In binaries, use the convenient catch-all error type `anyhow::Error`
- Free-form automation a-la `make` following [`cargo xtask`](https://github.com/matklad/cargo-xtask) specification

## Crates

- `ironvnc`: A meta crate re-exporting IronVNC crates for convenience.
- `ironvnc-core`: Provides the building blocks to implement the Virtual Network Computing Protocol (VNC).
- `ironvnc-connector`: State machines to drive a VNC connection sequence.
- `ironvnc-session`: State machines to drive a VNC session.
- `ironvnc-input`: Utilities to manage and build input packets.
- `ironvnc-graphics`: Image processing primitives.
- `ironvnc-rfc6143-pdu`: Decoding and encoding of the PDUs defined in RFC 6143.
- `ironvnc-rfc6143-impl`: Session preset and implementation for authentication defined in RFC 6143.
- `ironvnc-rfbext-pdu`: PDU encoding and decoding for RFB extended.
- `ironvnc-rfbext-impl`: Extended RFB session preset and authentication methods implementation.
- `ironard-pdu`: PDU encoding and decoding for ARD.
- `ironard-mvs`: ARD MVS codec implementation.
- `ironard-impl`: ARD session preset and authentication methods implementation.
- `ironrealvnc-pdu`: PDU encoding and decoding for RealVNC.
- `ironrealvnc-impl`: RealVNC session preset and authentication methods implementation.
- `irontightvnc-pdu`: PDU encoding and decoding for TightVNC.
- `irontightvnc-impl`: TightVNC session preset and authentication methods implementation.
- `ironultravnc-pdu`: PDU encoding and decoding for UltraVNC.
- `ironultravnc-impl`: UltraVNC session preset and authentication methods implementation.
- `ironvencrypt-pdu`: PDU encoding and decoding for VeNCrypt.
- `ironvencrypt-impl`: VeNCrypt session preset and authentication methods implementation.
- `ironvnc-qemu-pdu`: PDU encoding and decoding for QEMU VNC.
- `ironvnc-qemu-impl`: QEMU VNC session preset and authentication methods implementation.
- `ironvnc-vmware-pdu`: PDU encoding and decoding for VMware VNC.
- `ironvnc-vmware-impl`: VMware VNC session preset and authentication methods implementation.
- `ironvnc-idrac-pdu`: PDU encoding and decoding for iDRAC.
- `ironvnc-idrac-impl`: iDRAC session preset and authentication methods implementation.
- `ironvnc-async`: Provides `Future`s wrapping the connector state machines conveniently.
- `ironvnc-tokio`: Provides ironvnc-async traits implementation leveraging Tokio’s traits.
- `ironvnc-futures`: Provides ironvnc-async traits implementation leveraging futures’s traits.
- `ironvnc-stream-filter`: Provides filters for `FilteredStream`.
- `ironvnc-softbuffer`: `softbuffer`-based frontend for IronVNC viewer.
- `ironvnc-viewer`: Portable VNC viewer without GPU acceleration.
- `ironvnc-web`: WebAssembly high-level bindings targeting web browsers.
- `ironvnc-testsuite-core`: IronVNC test suite for core tier.
- `ironvnc-testsuite-extra`: IronVNC test suite for extra tier.
- `ironvnc-fuzzing`: Provides test case generators and oracles for use with fuzzing.
- `ironvnc-fuzz` (`fuzz` folder): Fuzz targets (or harnesses).
- `ironvnc-clipboard-types`: Provides types for implementing a clipboard.
- `ironvnc-clipboard`: Provides clipboard implementation for IronVNC clients.
- `ironvnc-compression`: Provides a set of common compression algorithms for VNC protocol implementation.
- `ironvnc-chat`: Provides structs for implementing a chat.
- `ironvnc-file-transfer`: Provides file transfer-related traits.
- `ironvnc-ui`: UI elements implemented via [iced-rs](https://github.com/iced-rs/iced).

## Bird’s eye view

As the RFB protocol is a truly "thin client" protocol, there are very few requirements for the client.
[RFC 6143], which defines the RFB protocol, describes the minimal set of non-optional features.
Everything else is basically an extension.
In line with this streamlined feature set, our implementation also embraces simplicity and prioritizes modularity.

The following flowchart illustrates the modular structure of our implementation:

```mermaid
flowchart RL
	subgraph Core tier
		%% Foundational
		ironvnc-core
		ironvnc-input
		ironvnc-graphics
        ironvnc-clipboard-types
		ironvnc-rfc6143-pdu
		ironvnc-rfc6143-impl --> ironvnc-rfc6143-pdu
		ironvnc-session --> ironvnc-rfc6143-pdu
		ironvnc-connector --> ironvnc-rfc6143-pdu

		%% Other "pdu" crates
		ironard-pdu
		ironultravnc-pdu
		irontightvnc-pdu
		ironvnc-idrac-pdu
		ironvnc-rfbext-pdu
		ironvnc-qemu-pdu
		ironvnc-vmware-pdu
		ironrealvnc-pdu
		ironvencrypt-pdu
	end

	subgraph Extra tier
		subgraph Impls
			ironard-impl --> ironard-pdu
			irontightvnc-impl --> irontightvnc-pdu
			ironultravnc-impl --> ironultravnc-pdu
			ironvnc-idrac-impl --> ironvnc-idrac-pdu
			ironvnc-rfbext-impl --> ironvnc-rfbext-pdu
			ironvnc-qemu-impl --> ironvnc-qemu-pdu
			ironvnc-vmware-impl --> ironvnc-vmware-pdu
			ironrealvnc-impl --> ironrealvnc-pdu			
			ironvencrypt-impl --> ironvencrypt-pdu
		end

		subgraph Codecs
			ironard-mvs --> ironvnc-graphics
		end

		ironvnc-file-transfer
        ironvnc-clipboard --> ironvnc-clipboard-types
		ironvnc-compression
		ironvnc-async
		ironvnc-chat
		ironvnc-connector
		ironvnc-tokio
        ironvnc-futures
	end

    subgraph Native viewer
		ironvnc-stream-filter
        ironvnc-softbuffer --> ironvnc-input & ironvnc-graphics
        ironvnc-ui --> ironvnc-softbuffer
    	ironvnc-viewer --> ironvnc-tokio & ironvnc-stream-filter & ironvnc-softbuffer & ironvnc-ui & Impls
    end

    subgraph Web
        ironvnc-web --> ironvnc-futures & Impls
    end

	%% Connections
	ironvencrypt-pdu --> ironvnc-core
	ironrealvnc-pdu --> ironvnc-core
	ironvnc-vmware-pdu --> ironvnc-core
	ironvnc-qemu-pdu --> ironvnc-core
	ironvnc-rfbext-pdu --> ironvnc-core
	irontightvnc-pdu --> ironvnc-core
	ironultravnc-pdu --> ironvnc-core
	ironvnc-compression --> ironvnc-core
	ironvnc-file-transfer --> ironvnc-core
	ironvnc-idrac-pdu --> ironvnc-core
	ironard-pdu --> ironvnc-core
	ironvnc-rfc6143-pdu --> ironvnc-core
	ironvnc-graphics --> ironvnc-core

	ironard-impl --> ironard-mvs

	ironultravnc-impl --> ironvnc-chat
	ironvnc-idrac-impl --> ironvnc-chat

	irontightvnc-impl --> ironvnc-file-transfer
	ironultravnc-impl --> ironvnc-file-transfer

	ironvnc-rfbext-impl --> ironvnc-compression
	ironultravnc-impl --> ironvnc-compression
	ironard-impl --> ironvnc-compression

	ironvnc-futures --> ironvnc-async
	ironvnc-tokio --> ironvnc-async

	ironvnc-async --> ironvnc-connector
	Impls --> ironvnc-connector

	Impls --> ironvnc-session
	ironvnc-chat --> ironvnc-session
	ironvnc-async --> ironvnc-session
	ironvnc-stream-filter --> ironvnc-session

	ironvnc-web --> ironvnc-clipboard
	ironvnc-viewer --> ironvnc-clipboard
	ironvnc-softbuffer --> ironvnc-clipboard
```

This approach results in a highly decoupled, parallel-compilable code and healthy compile times.

It’s generally fine for "impl" crates to depend on `ironvnc-rfc6143-impl` in order to "decorate" handlers:

- Override or extend a message handler
- Override or extend an action handler

For instance, `ironard` is decorating the `MouseButtonAction` handler in order to perform a conversion.

Furthermore, `ironvnc-rfc6143-pdu` is a bit special because it defines important types required by `ironvnc-connector` and `ironvnc-session`.

Otherwise, efforts should be made to keep a shallow dependency graph.

[RFC 6143]: https://datatracker.ietf.org/doc/html/rfc6143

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
