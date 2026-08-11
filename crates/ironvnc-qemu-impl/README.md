# IronVNC QEMU Impl

QEMU VNC session preset implementation.

`QemuPreset` registers support for QEMU's extension message (`255`) and its
pointer-motion, extended-key, audio, and LED-state pseudo-encodings. It also
registers `QemuAudioAction` and `QemuExtendedKeyAction`, and adapts standard
RFB pointer actions when QEMU switches to relative-pointer mode.

The preset deliberately does **not** alter the session's encoding set.
`QemuEncodingSet` identifies the QEMU portion, but QEMU only sends a
pseudo-rectangle when the client advertised the corresponding encoding. Add
its component encoding types to the caller's combined encoding set:

```rust
use ironvnc_core::define_encoding_set;
use ironvnc_qemu_pdu::encoding::{Audio, ExtendedKeyEvent, PointerMotionChange, QemuLedState};
use ironvnc_rfc6143_pdu::encoding::Raw;

define_encoding_set! {
    struct ClientEncodings => enum ClientEncoding {
        Raw,
        PointerMotionChange,
        ExtendedKeyEvent,
        Audio,
        QemuLedState,
    }
}
```

Pass `ClientEncodings` to `SessionBuilder::with_encoding_set` and apply the
standard RFC 6143 preset together with `QemuPreset`. Capability state is
available in `SessionCtx::extensions` as `QemuCapabilities`; QEMU input and
media updates are emitted as `SessionEvent::Custom` values containing
`QemuEvent`.
