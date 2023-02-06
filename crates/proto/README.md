# IronVNC Proto

Packet encoding and decoding.

## Design

- No I/O
- Trivial to fuzz
- `no_std`
- Use `Bytes` and `BytesMut` from the `bytes` crate
- Use `BStr` and `BString` from the `bstr` crate

### Why `bstr`?

It is strongly recommended for new VNC implementations to use the UTF-8 encoding for strings.
However, clients and servers should be prepared to receive invalid UTF-8 sequences at all times.
These can occur as a result of historical ambiguity or because of bugs.
Neither case should result in lost protocol synchronization.
The `bstr` crate enables us to handle arbitrary bytes that we expect to be mostly UTF-8.
