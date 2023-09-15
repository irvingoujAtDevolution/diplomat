# IronVNC Connector

This crate provides a state machine to drive a VNC connection sequence.
It supports all RFB versions handshaking (3.3, 3.7 and 3.8) and will perform the
basic VNC security handshakes out of the box (everything found in `RFC6143`).
Advanced security selectors and handshakes are provided in separate crates.

There is no state machine for the final stage (normal protocol interaction).
At this point, all you need are wrapper types like `MandatoryClientMessage` and
`MandatoryServerMessage` to encode / decode frames. The `StateMachine` trait may be
used to provide further abstraction in a separate crate as necessary.

## Design

- Keep it simple
- No I/O
- `no_std`
