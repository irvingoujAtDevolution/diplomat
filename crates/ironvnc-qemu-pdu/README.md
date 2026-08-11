# IronVNC QEMU PDU

Protocol data units for the QEMU VNC extensions.

The crate provides:

- client QEMU messages for extended key events and audio enable, disable, and
  format selection;
- server QEMU audio begin, end, and data messages;
- QEMU framebuffer pseudo-encodings for capability negotiation, pointer-motion
  mode changes, and LED-state updates.

All multi-byte protocol fields use network byte order. Use
[`client::QemuClientMessage`] and [`server::QemuServerMessage`] with the
`ironvnc_core` `Encode`, `Decode`, and `FindLength` traits. Use
[`encoding::QemuEncodingSet`] in the RFB `SetEncodings` request to advertise
the extensions supported by the client.
