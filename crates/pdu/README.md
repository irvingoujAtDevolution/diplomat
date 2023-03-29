# IronVNC PDU

This crate provides the building blocks to implement VNC PDU encoding and decoding.
It only implements the most basic VNC messages (everything found in `RFC6143`).
More advanced extensions are provided in separate crates.

## About strings

In this crate, VNC strings are processed as raw bytes and wrapped into the `VncStr` type.

Indeed, while it is strongly recommended for new VNC implementations to use the UTF-8 encoding for
strings, clients and servers should be prepared to receive invalid UTF-8 sequences at all times.
These can occur as a result of historical ambiguity or because of bugs. Neither case should result
in lost protocol synchronization.

No facility to work with these strings are provided by the `VncStr` wrapper.
However, `bstr` integration is optionally provided through the `bstr` feature.
The `bstr` crate builds on top of `Vec<u8>` and `&[u8]`, with additional string oriented methods.
That way one can easily handle arbitrary bytes that are expected to be mostly UTF-8.

## Design

- Keep it simple
- No I/O
- Trivial to fuzz
- `no_std`
