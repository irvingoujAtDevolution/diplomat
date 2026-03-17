# Architecture

This document describes the high-level architecture of IronVNC.
IronVNC is a collection of Rust crates implementing the Virtual Network Computing (VNC) protocol.
It provides a universal API for connecting and interacting with various VNC servers.
Since the RFB protocol allows for extending its functionality, many VNC servers introduce unique features.
This makes specific server viewers incompatible with other VNC servers.
IronVNC addresses this by offering a flexible API that ensures better interoperability with different VNC
implementations.

For testing purposes, IronVNC includes a robust testing infrastructure.
It also provides [a native viewer](./crates/ironvnc-viewer) that developers can use to connect to VNC servers, making it
easier to test implementations.

## Architecture Diagram

```mermaid
---
config:
  layout: elk
  look: neo
title: IronVNC Architecture Overview
---
flowchart RL
    subgraph core_tier["**Core Tier**"]
        ironvnc_core("ironvnc-core")
        ironvnc_input("ironvnc-input")
        ironvnc_graphics("ironvnc-graphics")
        ironvnc_clipboard_types("ironvnc-clipboard-types")
        ironvnc_rfc6143_pdu("ironvnc-rfc6143-pdu")
        ironvnc_rfc6143_impl("ironvnc-rfc6143-impl")
        ironvnc_session("ironvnc-session")
        ironvnc_connector("ironvnc-connector")
        ironard_pdu("ironard-pdu")
        ironultravnc_pdu("ironultravnc-pdu")
        irontightvnc_pdu("irontightvnc-pdu")
        ironvnc_idrac_pdu("ironvnc-idrac-pdu")
        ironvnc_rfbext_pdu("ironvnc-rfbext-pdu")
        ironvnc_qemu_pdu("ironvnc-qemu-pdu")
        ironvnc_vmware_pdu("ironvnc-vmware-pdu")
        ironrealvnc_pdu("ironrealvnc-pdu")
        ironvencrypt_pdu("ironvencrypt-pdu")
    end
    subgraph extra["**Extension of Core Modules and Helpers**"]
        ironvnc_file_transfer("ironvnc-file-transfer")
        ironvnc_clipboard("ironvnc-clipboard")
        ironvnc_compression("ironvnc-compression")
        ironvnc_async("ironvnc-async")
        ironvnc_stream_filter("ironvnc-stream-filter")
        ironvnc_chat("ironvnc-chat")
        ironvnc_tokio("ironvnc-tokio")
        ironvnc_futures("ironvnc-futures")
        ironvnc_cfg("ironvnc-cfg")
    end
    subgraph impls["**Protocol Implementations**"]
        ironard_mvs("ironard-mvs")
        ironard_impl("ironard-impl")
        irontightvnc_impl("irontightvnc-impl")
        ironultravnc_impl("ironultravnc-impl")
        ironvnc_idrac_impl("ironvnc-idrac-impl")
        ironvnc_rfbext_impl("ironvnc-rfbext-impl")
        ironvnc_qemu_impl("ironvnc-qemu-impl")
        ironvnc_vmware_impl("ironvnc-vmware-impl")
        ironrealvnc_impl("ironrealvnc-impl")
        ironvencrypt_impl("ironvencrypt-impl")
    end
    subgraph viewer["**Native Viewer**"]
        ironvnc_softbuffer("ironvnc-softbuffer")
        ironvnc_ui("ironvnc-ui")
        ironvnc_viewer("ironvnc-viewer")
    end
    subgraph web["**WebAssembly bindings**"]
        ironvnc_web("ironvnc-web")
    end
    subgraph testing["**Testing**"]
        ironvnc_fuzzing("ironvnc-fuzzing")
        ironvnc_testsuite_core("ironvnc-testsuite-core")
        ironvnc_testsuite_extra("ironvnc-testsuite-extra")
    end
    subgraph LEGEND["Legend"]
        core_tier_l["Core Tier"]
        impls_l["Protocol Implementations"]
        extra_l["Extension of Core Modules and Helpers"]
        viewer_l["Native Viewer"]
        testing_l["Testing"]
        web_l["Web UI"]
    end
    ironvnc_rfc6143_impl --> ironvnc_rfc6143_pdu
    ironvnc_session --> ironvnc_rfc6143_pdu
    ironvnc_connector --> ironvnc_rfc6143_pdu
    ironvnc_rfbext_impl --> ironvnc_rfbext_pdu & ironvnc_compression
    ironard_impl --> ironard_pdu & ironard_mvs & ironvnc_compression
    ironultravnc_impl --> ironultravnc_pdu & ironvnc_chat & ironvnc_file_transfer & ironvnc_compression
    irontightvnc_impl --> irontightvnc_pdu & ironvnc_file_transfer
    ironvnc_idrac_impl --> ironvnc_idrac_pdu & ironvnc_chat
    ironvnc_qemu_impl --> ironvnc_qemu_pdu
    ironvnc_vmware_impl --> ironvnc_vmware_pdu
    ironrealvnc_impl --> ironrealvnc_pdu
    ironvencrypt_impl --> ironvencrypt_pdu
    ironvencrypt_pdu --> ironvnc_core
    ironrealvnc_pdu --> ironvnc_core
    ironvnc_vmware_pdu --> ironvnc_core
    ironvnc_qemu_pdu --> ironvnc_core
    ironvnc_rfbext_pdu --> ironvnc_core
    irontightvnc_pdu --> ironvnc_core
    ironvnc_compression --> ironvnc_core
    ironvnc_file_transfer --> ironvnc_core
    ironvnc_idrac_pdu --> ironvnc_core
    ironard_pdu --> ironvnc_core
    ironvnc_rfc6143_pdu --> ironvnc_core
    ironvnc_graphics --> ironvnc_core
    ironvnc_clipboard --> ironvnc_clipboard_types
    ironard_mvs --> ironvnc_graphics
    ironvnc_softbuffer --> ironvnc_input & ironvnc_graphics & ironvnc_clipboard
    ironvnc_ui --> ironvnc_softbuffer
    ironvnc_viewer --> ironvnc_tokio & ironvnc_stream_filter & ironvnc_softbuffer & ironvnc_ui & impls & ironvnc_clipboard & ironvnc_cfg
    ironvnc_web --> ironvnc_futures & impls & ironvnc_clipboard & ironvnc_cfg
    ironvnc_futures --> ironvnc_async
    ironvnc_tokio --> ironvnc_async
    ironvnc_async --> ironvnc_connector & ironvnc_session
    ironvnc_chat --> ironvnc_session
    ironvnc_stream_filter --> ironvnc_session
    impls --> ironvnc_connector & ironvnc_session
    ironvnc_fuzzing --> core_tier & extra
    ironvnc_testsuite_core --> core_tier & extra
    ironvnc_testsuite_extra --> core_tier & extra
    style core_tier_l fill: #e1ecfc
    style impls_l fill: #eafbe1
    style extra_l fill: #fff2cc
    style viewer_l fill: #d8f5fa
    style testing_l fill: #FFCDD2
    style web_l fill: #f7e1fa
    style impls fill: #eafbe1, stroke: #228c1d, stroke-width: 2px
    style core_tier fill: #e1ecfc, stroke: #0366d6, stroke-width: 2px
    style extra fill: #fff2cc, stroke: #e25822, stroke-width: 2px
    style web fill: #f7e1fa, stroke: #b14fcf, stroke-width: 2px
    style viewer fill: #d8f5fa, stroke: #0989a3, stroke-width: 2px
    style testing fill: #FFCDD2
    linkStyle 3 stroke: #00C853, fill: none
    linkStyle 4 stroke: #00C853, fill: none
    linkStyle 5 stroke: #00C853, fill: none
    linkStyle 6 stroke: #000000, fill: none
    linkStyle 7 stroke: #00C853, fill: none
    linkStyle 8 stroke: #00C853, fill: none
    linkStyle 9 stroke: #00C853, fill: none
    linkStyle 10 stroke: #00C853, fill: none
    linkStyle 11 stroke: #00C853, fill: none
    linkStyle 12 stroke: #00C853, fill: none
    linkStyle 13 stroke: #00C853, fill: none
    linkStyle 14 stroke: #00C853, fill: none
    linkStyle 15 stroke: #00C853, fill: none
    linkStyle 16 stroke: #00C853, fill: none
    linkStyle 17 stroke: #00C853, fill: none
    linkStyle 18 stroke: #00C853, fill: none
    linkStyle 19 stroke: #00C853, fill: none
    linkStyle 25 stroke: #FF6D00, fill: none
    linkStyle 26 stroke: #FF6D00, fill: none
    linkStyle 27 stroke: #FF6D00, fill: none
    linkStyle 31 stroke: #FF6D00, fill: none
    linkStyle 32 stroke: #FF6D00, fill: none
    linkStyle 33 stroke: #00C853, fill: none
    linkStyle 34 stroke: #2962FF, fill: none
    linkStyle 35 stroke: #2962FF, fill: none
    linkStyle 36 stroke: #2962FF, fill: none
    linkStyle 37 stroke: #000000, fill: none
    linkStyle 38 stroke: #2962FF, fill: none
    linkStyle 41 stroke: #000000, fill: none
    linkStyle 42 stroke: #2962FF, fill: none
    linkStyle 43 stroke: #2962FF, fill: none
    linkStyle 44 stroke: #2962FF, fill: none
    linkStyle 45 stroke: #AA00FF, fill: none
    linkStyle 46 stroke: #AA00FF, fill: none
    linkStyle 47 stroke: #AA00FF, fill: none
    linkStyle 48 stroke: #AA00FF, fill: none
    linkStyle 49 stroke: #000000, fill: none
    linkStyle 50 stroke: #000000, fill: none
    linkStyle 51 stroke: #FF6D00, fill: none
    linkStyle 52 stroke: #FF6D00, fill: none
    linkStyle 53 stroke: #FF6D00, fill: none
    linkStyle 54 stroke: #2962FF, fill: none
    linkStyle 55 stroke: #00C853, fill: none
    linkStyle 56 stroke: #00C853, fill: none
    linkStyle 57 stroke: #D50000, fill: none
    linkStyle 58 stroke: #D50000, fill: none
    linkStyle 59 stroke: #D50000, fill: none
    linkStyle 60 stroke: #D50000, fill: none
    linkStyle 61 stroke: #D50000, fill: none
    linkStyle 62 stroke: #D50000, fill: none
```

## Code Map

This section talks briefly about various important directories and data structures.

Note also which crates are **API Boundaries**.
The **API Boundary** represents the public API of a crate. It defines the functions, types, and traits that external
users interact with.
Since other components depend on this interface, changes to the API boundary must be carefully managed to avoid breaking
compatibility.
Remember, [rules at the boundary are different](https://www.tedinski.com/2018/02/06/system-boundaries.html).

### Core Tier

Set of foundational libraries for which strict quality standards must be observed.
Note that all crates in this tier are **API Boundaries**.
Pay attention to the "**Architecture Invariant**" sections.
The core modules provide the essential building blocks for implementing the basics of the RFB protocol
and developing a thin client with only the necessary features.

**Architecture Invariant**: doing I/O is not allowed for these crates.

**Architecture Invariant**: all these crates must be fuzzed.

**Architecture Invariant**: must be `#[no_std]`-compatible (optionally using the `alloc` crate).
Usage of the standard library must be opt-in through a feature flag called `std`.

**Architecture Invariant**: platform-dependent code (`#[cfg(windows)]` and such) is allowed in case it guards
platform-specific features, but it should be avoided if possible.
If it is necessary, it should be isolated in a separate module or crate.

**Architecture Invariant**: no non-essential dependency is allowed.

**Architecture Invariant**: no proc-macro dependency. Dependencies such as `syn` should be pushed
as far as possible from the foundational crates so they don't become too much of a compilation bottleneck.
[Compilation time is a multiplier for everything][why-care-about-build-time].
The paper [Developer Productivity For Humans, Part 4: Build Latency, Predictability,
and Developer Productivity][developer-productivity] by Ciera Jaspan and Collin Green,
Google researchers, also elaborates on why it is important to keep build times low.

**Architecture Invariant**: unless the performance, usability, or ergonomic gain is really worth it,
the amount of [monomorphization] incurred in downstream user code should be minimal to avoid
binary bloat and to keep compilation as parallel as possible.
Large generic functions should be avoided if possible.

[why-care-about-build-time]: https://matklad.github.io/2021/09/04/fast-rust-builds.html#Why-Care-About-Build-Times

[developer-productivity]: https://www.computer.org/csdl/magazine/so/2023/04/10176199/1OAJyfknInm

[monomorphization]: https://rustc-dev-guide.rust-lang.org/backend/monomorph.html

#### [`crates/ironvnc`](./crates/ironvnc)

Meta crate re-exporting important crates.

**Architecture Invariant**: this crate re-exports other crates and does not provide anything else.

#### [`crates/ironvnc-core`](./crates/ironvnc-core)

Common traits and types for implementing VNC protocol.

This crate is motivated by the fact that only a few items are required to build most of the other crates.
To move these crates up in the compilation tree, `ironvnc-core` must remain small, with very few dependencies.
It contains the most "low-context" building blocks.

The most notable traits are `Decode`/`DecodeBody` and `Encode`/`EncodeBody`, which are used to define a common interface
for PDU encoding and decoding.
These are dyn-compatible, and must remain so.

The most notable types are `ReadCursor`, `WriteCursor`, and `WriteBuf`, which are used pervasively for encoding and
decoding in a `no_std` context.

#### [`crates/ironvnc-rfc6143-pdu`](./crates/ironvnc-rfc6143-pdu)

Provides encoding and decoding of PDUs defined in [RFC 6143](https://datatracker.ietf.org/doc/html/rfc6143) (RFB
protocol).

#### [`crates/ironvnc-rfc6143-impl`](./crates/ironvnc-rfc6143-impl)

Implementation for session preset, the Raw decoder (Raw is the mandatory codec supported by all VNC clients and
servers),
and authentication defined in [RFC 6143](https://datatracker.ietf.org/doc/html/rfc6143) based on [
`crates/ironvnc-rfc6143-pdu`](./crates/ironvnc-rfc6143-pdu).

#### [`crates/ironvnc-connector`](./crates/ironvnc-connector)

Provides state machines to drive a VNC connection sequence.

The most notable traits are `SecurityHandshake` and `Sequence`, which are used to define the security handshake
interface for different security types.
These traits are dyn-compatible, and must remain so.

#### [`crates/ironvnc-session`](./crates/ironvnc-session)

Provides the session handling functionality to drive a VNC session.

The most notable traits are `SessionPreset`, `MessageHandler`, `ActionHandler`, and `RectangleHandler`,
which are used to define the session handling interface for different protocols.

The most notable type is `Session`, which is used to drive the VNC session.

#### [`crates/ironvnc-graphics`](./crates/ironvnc-graphics)

Image processing primitives.

The most notable trait is `PixelsDecoder`, which is used to define a common interface for decoding pixel data in
different encodings.

The most notable type is `Framebuffer`, which is used to represent the framebuffer image and write pixel data into it.

#### [`crates/ironvnc-input`](./crates/ironvnc-input)

Utilities to manage and build VNC input packets.

#### [`crates/ironvnc-clipboard-types`](./crates/ironvnc-clipboard-types)

Provides types for implementing a clipboard.

#### [`crates/ironvnc-rfbext-pdu`](./crates/ironvnc-rfbext-pdu)

Provides encoding and decoding of PDUs defined in the extended version
of [RFB](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst) protocol that are common between different
clients and servers.

#### [`crates/ironrealvnc-pdu`](./crates/ironrealvnc-pdu)

Provides encoding and decoding of PDUs for implementing
the [RSA-AES](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#rsa-aes-security-type) security type.

#### [`crates/ironvencrypt-pdu`](./crates/ironvencrypt-pdu)

Provides encoding and decoding of PDUs for implementing
the [VeNCrypt](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt) security type.

#### [`crates/ironvnc-vmware-pdu`](./crates/ironvnc-vmware-pdu)

Provides PDUs encoding and decoding for VMware session, based on the FreeVNC [vmrc.h] and [vmrc.c] implementation.

[vmrc.h]: https://github.com/Devolutions/freevnc/blob/master/include/freevnc/vmrc.h

[vmrc.c]: https://github.com/Devolutions/freevnc/blob/master/libfreevnc/vmrc.c

#### [`crates/ironard-pdu`](./crates/ironard-pdu)

Provides PDUs encoding and decoding for ARD session, based on the FreeVNC [ard.h] and [ard.c] implementation.

[ard.h]: https://github.com/Devolutions/freevnc/blob/master/include/freevnc/ard.h

[ard.c]: https://github.com/Devolutions/freevnc/blob/master/libfreevnc/ard.c

#### [`crates/irontightvnc-pdu`](./crates/irontightvnc-pdu)

Provides PDUs encoding and decoding for TightVNC session.

#### [`crates/ironvnc-idrac-pdu`](./crates/ironvnc-idrac-pdu)

Provides PDUs encoding and decoding for iDRAC (Integrated Dell Remote Access Controller) session, based on the
FreeVNC [drac.h] and [drac.c] implementation.

[drac.h]: https://github.com/Devolutions/freevnc/blob/master/include/freevnc/drac.h

[drac.c]: https://github.com/Devolutions/freevnc/blob/master/libfreevnc/drac.c

#### [`crates/ironvnc-qemu-pdu`](./crates/ironvnc-qemu-pdu)

Provides PDUs encoding and decoding for QEMU session.
This module doesn't have any code at the moment.

#### [`crates/ironultravnc-pdu`](./crates/ironultravnc-pdu)

Provides PDUs encoding and decoding for UltraVNC session.

### Extra Tier

Higher-level libraries and binaries built on top of the core tier.

IronVNC extra modules can be grouped into several categories.

#### Extensions of Core Modules

Core module extensions enhance the functionality of core components, making it easier to work with them.
This is particularly useful for the native viewer and web bindings.

##### [`crates/ironvnc-async`](./crates/ironvnc-async)

Provides `Future`s wrapping the state machines conveniently.

This crate is an **API Boundary**.

##### [`crates/ironvnc-tokio`](./crates/ironvnc-tokio)

Provides `ironvnc-async` traits implementation leveraging [tokio](https://docs.rs/tokio/latest/tokio/)'s traits.

This crate is an **API Boundary**.

##### [`crates/ironvnc-futures`](./crates/ironvnc-futures)

Provides an `ironvnc-async` traits implementation leveraging [futures](https://docs.rs/futures/latest/futures/)' traits.

This crate is an **API Boundary**.

##### [`crates/ironvnc-stream-filter`](./crates/ironvnc-stream-filter)

Provides stream filters that can be used with `FilteredStream` from [`ironvnc-tokio`](./crates/ironvnc-tokio)
to filter incoming packets from the server.

This crate is an **API Boundary**.

##### [`crates/ironvnc-clipboard`](./crates/ironvnc-clipboard)

Provides clipboard implementation for IronVNC clients.

This crate is an **API Boundary**.

#### Helpers for Implementing Non-Standard Features

Helper modules assist in implementing additional functionality beyond the core RFB protocol.

##### [`crates/ironvnc-chat`](./crates/ironvnc-chat)

Provides types for implementing a chat functionality.

This crate is an **API Boundary**.

##### [`crates/ironvnc-file-transfer`](./crates/ironvnc-file-transfer)

Provides traits and types for implementing a file transfer functionality.

This crate is an **API Boundary**.

##### [`crates/ironvnc-compression`](./crates/ironvnc-compression)

Provides a set of common compression algorithms.

This crate is an **API Boundary**.

##### [`crates/ironvnc-cfg`](./crates/ironvnc-cfg)

Provides common configuration-related types for [IronVNC viewer](./crates/ironvnc-viewer)
and [WASM bindings](./crates/ironvnc-web).

This crate is not an **API Boundary**, but an implementation detail for the viewer and web bindings.

#### Protocol Implementations

IronVNC modules implementing different VNC extension protocols.
Note that all protocol implementation crates are **API Boundaries**.

##### [`crates/ironvnc-rfbext-impl`](./crates/ironvnc-rfbext-impl)

Provides implementation of the [RFB](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst) protocol extensions
that are common between different clients and servers.

##### [`crates/ironard-impl`](./crates/ironard-impl)

Provides implementation of the ARD session protocol, based on the FreeVNC [ard.h] and [ard.c] implementation.

[ard.h]: https://github.com/Devolutions/freevnc/blob/master/include/freevnc/ard.h

[ard.c]: https://github.com/Devolutions/freevnc/blob/master/libfreevnc/ard.c

##### [`crates/ironard-mvs`](./crates/ironard-mvs)

Provides implementation of the MVS (Multi Variant Stream) codec used in ARD session, based on the FreeVNC [mvs.h]
and [mvs.c] implementation.

[mvs.h]: https://github.com/Devolutions/freevnc/blob/master/include/freevnc/mvs.h

[mvs.c]: https://github.com/Devolutions/freevnc/blob/master/libfreevnc/mvs.c

##### [`crates/ironrealvnc-impl`](./crates/ironrealvnc-impl)

Provides implementation of
the [RSA-AES](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#rsa-aes-security-type) security type.

##### [`crates/irontightvnc-impl`](./crates/irontightvnc-impl)

Provides implementation of the TightVNC session protocol.

##### [`crates/ironultravnc-impl`](./crates/ironultravnc-impl)

Provides implementation of the UltraVNC session protocol.

##### [`crates/ironvencrypt-impl`](./crates/ironvencrypt-impl)

Provides implementation of the [VeNCrypt](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#vencrypt)
security type.

##### [`crates/ironvnc-idrac-impl`](./crates/ironvnc-idrac-impl)

Provides implementation of the iDRAC (Integrated Dell Remote Access Controller) session protocol, based on the
FreeVNC [drac.h] and [drac.c] implementation.

[drac.h]: https://github.com/Devolutions/freevnc/blob/master/include/freevnc/drac.h

[drac.c]: https://github.com/Devolutions/freevnc/blob/master/libfreevnc/drac.c

##### [`crates/ironvnc-qemu-impl`](./crates/ironvnc-qemu-impl)

Provides implementation of the QEMU session protocol.
It is not implemented yet.

##### [`crates/ironvnc-vmware-impl`](./crates/ironvnc-vmware-impl)

Provides implementation of the VMware session protocol, based on the FreeVNC [vmrc.h] and [vmrc.c] implementation.

[vmrc.h]: https://github.com/Devolutions/freevnc/blob/master/include/freevnc/vmrc.h

[vmrc.c]: https://github.com/Devolutions/freevnc/blob/master/libfreevnc/vmrc.c

#### IronVNC Viewer Modules

##### [`crates/ironvnc-viewer`](./crates/ironvnc-viewer)

Portable VNC viewer without GPU acceleration.

##### [`crates/ironvnc-ui`](./crates/ironvnc-ui)

Provides UI elements implemented via [iced-rs](https://docs.rs/iced/latest/iced/).

##### [`crates/ironvnc-softbuffer`](./crates/ironvnc-softbuffer)

Provides cross-platform image rendering framework for IronVNC viewer
leveraging [softbuffer](https://docs.rs/softbuffer/latest/softbuffer/) in combination
with [winit](https://github.com/rust-windowing/winit).

#### WebAssembly Bindings

##### [`crates/ironvnc-web`](./crates/ironvnc-web)

WebAssembly high-level bindings targeting web browsers.

This crate is an **API Boundary** (WASM module).

#### Web-Client Related Modules

##### [`web-client/iron-remote-desktop-vnc`](./web-client/iron-remote-desktop-vnc)

Implementation of the TypeScript interfaces exposed by WebAssembly bindings from `ironvnc-web`.

This crate is an **API Boundary**.

### Testing and Utilities Tier

Crates that are not a part of the public API. This is mostly test suites, fuzzing oracles, build automation tools and so
on.

**Architecture Invariant**: these crates are not, and will never be, an **API Boundary**.

#### [`crates/ironvnc-testsuite-core`](./crates/ironvnc-testsuite-core)

Contains all property-based tests for all PDUs in IronVNC, along with several unit tests for core components and video
decoders.
These tests are organized into modules and compiled into a single binary.

Note: The term `unit tests` is used here for convenience. According to the Rust specification, these tests are
technically integration tests.
We refer to them as `unit tests` because they focus on testing small, isolated parts of the system.

#### [`crates/ironvnc-testsuite-extra`](./crates/ironvnc-testsuite-extra)

Contains all integration tests for code living in the extra tier, in a single binary, organized in modules.

#### [`crates/ironvnc-fuzzing`](./crates/ironvnc-fuzzing)

Provides test case generators and oracles for use with fuzzing.

#### [`fuzz`](./fuzz)

Fuzz targets that leverage generators and oracles in `crates/ironvnc-fuzzing`.

#### [`xtask`](./xtask)

IronVNC's free-form automation using Rust code.

#### [`ffi`](./ffi)

FFI bindings for IronVNC.

#### [`bench`](./bench)

Benchmarks for IronVNC's pixel decoders.

## Data Flow

**Architecture Invariant**: The `Core`, `Extra`, and `Protocol Implementations` tier crates are I/O-independent.
We follow design which is called `sans-IO`, and it allows for better testability, maintainability, and portability.
See [sans-IO](https://sans-io.readthedocs.io/how-to-sans-io.html) to better understand the design.

The client application owns the network stream and is responsible for reading and writing raw bytes.
It interacts with the session by:

- Reading raw bytes from the stream and passing them to the session.
- Passing the output buffer (`WriteBuf`) to the session that writes encoded response messages into. The bytes are then
  sent to the stream.
- Polling session events emitted by the session to react to state changes.
- Passing session actions to the session to trigger outbound behavior such as keyboard or mouse input.

The crate tiers are organized around the following design principles:

* **Core**: foundational crates with minimal dependencies, focused on protocol, encoding, low-level building blocks, and sans-I/O design
* **Extra**: higher-level crates that may rely on heavier dependencies and cover composition, I/O, system integration, and UI concerns

We use the `MustPoll` and `ReadyToProcess` type token pair, which enforces correct event-pump ordering at compile time.
This ensures that the client cannot process frames repeatedly without first polling the event queue.
After processing a frame, the session transitions to the `MustPoll` state, requiring the events to be polled
before the next frame can be processed. This design prevents incorrect usage and eliminates the entire class of runtime
errors.

### Connection Phase

The connection phase is driven by the `ironvnc-connector` crate, which provides a state machine that handles the full
connection sequence.

The connector is responsible for performing the protocol version negotiation, selecting and executing the security type
handshake, and receiving the `ServerInit` message.
On reaching the `Connected` state, the connector yields a `ServerInit` value that is used to initialize the session.

### Session Phase

The session phase is driven by the `ironvnc-session` crate. The session is a handler dispatch loop.
The client feeds it one complete frame at a time (framing is determined by `Session::find_frame_length`),
and the session dispatches it to the appropriate registered handler based on the message type byte.

Framebuffer update messages follow a dedicated fast path: the update is decoded, each rectangle is dispatched to a
`RectangleHandler` by encoding ID,
pixels are written into the `Framebuffer`, and a new `FramebufferUpdateRequest` is sent unless `continuous-update` mode
is active.
All other messages are dispatched to a registered `MessageHandler`.

Client-side interactions (keyboard, mouse, clipboard, etc.) are dispatched as actions to a registered `ActionHandler`.

## Protocol Implementation Convention

Every protocol implementation in IronVNC - both the core RFC6143 and vendor-specific extensions - follows the same code
organization convention:
a **PDU** crate paired with an **Impl** crate.
They implement the traits defined in the `Core` tier crates, so adding a new protocol requires no changes to the core.

You can find an example in any `pdu`/`impl` crate pair in the `./crates` directory.
For example, `ironard-pdu` and `ironard-impl` together implement the ARD session protocol extension.

### PDU Crate

The PDU crate defines the new message structures and implements encoding and decoding using the `Encode` and `Decode`
traits from the `ironvnc-core` crate.
The **Impl** crate uses these structures to decode incoming packets and to encode outgoing messages.

New encodings can be defined by implementing the `Encoding` trait from `ironvnc-core`.
Encodings are defined in the `encodings.rs` module and registered in an encoding set, which the client provides to the
session builder.
The default encoding set for IronVNC is `IronEncodingSet`, defined in the `ironvnc-cfg` crate.

### Impl Crate

#### Session Preset

A session preset defines the set of message handlers, rectangle handlers, and action handlers provided by the protocol
implementation.
It is implemented as a structure (or as a function) that implements the `SessionPreset` trait from the `ironvnc-session`
crate.
The trait has `pre_apply`, `apply`, and `post_apply` methods, which are used to register the handlers and perform
additional setup.
The session preset is located in the `session.rs` module.
The client applies the preset when building a session.

To share state between handlers, the `SessionCtx.extensions` can be used.
It is a type-keyed map that allows arbitrary state to be stored and retrieved by type, enabling handlers to share
contextual data during session processing.
Example:

```rust
// Inserting the encryption context into session extensions.
session.ctx_mut().extensions.insert(ArdInputEncryptor {
session_key: self .session_key.clone(),
last_event_time: None,
});

// Retrieving the encryption context from session extensions.
let encryptor = session.ctx_mut().extensions.get_mut::<ArdInputEncryptor>() ?;
```

#### Message Handler

A message handler processes an incoming message from the server.
It implements the `MessageHandler` trait from the `ironvnc-session` crate.

It is registered in the session by calling the `register_message_handler` method on the `Session` instance passed to the
`apply` method of the session preset.

#### Action Handler

An action handler processes local client actions, such as keyboard input or clipboard updates.
The action is defined as a structure implementing the `SessionAction` marker trait.
The action is handled by a function that accepts the action structure as its first argument.

It is registered by calling `register_action_handler` with the handler function.

#### Rectangle Handler

A rectangle handler processes incoming rectangles from the server.
A rectangle is a part of the framebuffer update message and represents a specific encoding.

It is registered by calling `register_rectangle_handler` with a structure implementing the `RectangleHandler` trait.

#### Sending Messages to the Server

Handlers may need to send a message to the server in response to a session action or a server message.
For this purpose, handlers receive an `out` argument - a `WriteBuf` whose contents are sent to the server after all
handlers complete.
Bytes are typically written using the `encode_buf` method on a PDU type implementing the `Encode` trait.

For example:

```rust
ArdSendClipboard {
promised: false,
uncompressed_size,
compressed_data,
}
.encode_buf(out) ?;
```

#### Enqueueing Session Events

Handlers may need to emit a session event to communicate state changes to the rest of the application.
This is done by enqueuing an event into the session event queue, which is processed after all handlers complete.
The event queue is accessible via `SessionCtx`.

For example:

```rust
ctx.event_queue.enqueue(SessionEvent::PointerMoved { x, y });
```

#### Security Type

A security type defines a new authentication method.
It is implemented as a structure that implements the `SecurityHandshake` trait from the `ironvnc-connector` crate.
The structure must also implement the `Sequence` trait, which defines the state machine responsible for executing the
authentication algorithm.

During the connection phase, the client selects the security type using the security selector.
The default security selector used by IronVNC clients is `IronSecuritySelector`, defined in the `ironvnc-cfg` crate.

## Cross-Cutting Concerns

This section talks about the things which are everywhere and nowhere in particular.

### General

- Dependency injection when runtime information is necessary in core tier crates (no system call such as `gethostname`)
- Keep non-portable code out of core tier crates
- Make crates `no_std`-compatible wherever possible
- Facilitate fuzzing
- Place property-based and unit tests in the `ironvnc-testsuite-core` crate
- Place integration tests that verify the system as a whole in the `ironvnc-testsuite-extra` crate
- In libraries, provide concrete hand-crafted error types
- In binaries, use the convenient catch-all error type `anyhow::Error`
- For logging use the [`tracing`](https://docs.rs/tracing/latest/tracing/) crate.
- Free-form automation a-la `make` following [`cargo xtask`](https://github.com/matklad/cargo-xtask) specification
- Public functions in testsuite crates do not require doc comments

### Continuous Integration

We use GitHub Actions and our workflows simply run `cargo xtask`.
The expectation is that, if `cargo xtask ci` passes locally, the CI will be green as well.

**Architecture Invariant**: `cargo xtask ci` and CI workflow must be logically equivalent.
It must be the case that a successful `cargo xtask ci` run implies a successful CI workflow run and vice versa.

### Error Handling

We use the `anyhow::Error` type for error handling in binaries and hand-crafted error types in libraries.

Clients set the panic hook to catch panics and convert them into errors instead of terminating the application.

### Testing

#### Test at the Boundaries (test features, not code)

We should focus on testing the public API of libraries (keyword: **API boundary**).
That's why most (if not all) tests should go into the `ironvnc-testsuite-core` and `ironvnc-testsuite-extra` crates.

#### Do Not Depend on External Resources

**Architecture Invariant**: tests do not depend on any kind of external resources, they are perfectly reproducible.

#### Property-Based Testing

IronVNC uses property-based tests to verify certain properties of PDU structures with arbitrary payloads.
When a failure is found, the `proptest` testing framework automatically minimizes the input to find the smallest
possible test case that reproduces the problem.

Property-based tests are defined in the `ironvnc-testsuite-core` module.

The key properties verified in IronVNC include:

- `frame_length`: Ensures that the encoding function writes the exact number of bytes specified by the frame length
  property,
  and that the decoding function reads the same number of bytes.
- `round_trip`: Validates both `encode -> decode` and `decode -> encode` round-trip tests, ensuring that the structure
  remains identical after transformation.

In addition to PDUs, property-based tests are also implemented for core components such as `ClientConnector` to validate
different behaviors and constraints.

#### Fuzzing

Fuzzing verifies that the implementation does not panic and correctly manages unexpected cases when working with
arbitrary data.

See [`fuzz/README.md`](./fuzz/README.md).

#### Readability

Do not include huge binary chunks directly in source files (`*.rs`).
Place these in separate files (`*.bin`, `*.bmp`) and include them using macros such as `include_bytes!` or
`include_str!`.

#### Use `rstest` for Fixture-Based Testing

When a test can be generalized for multiple inputs, use [`rstest`](https://github.com/la10736/rstest) to avoid code
duplication.