# IronVNC Connector

This crate provides a state machine to drive a VNC connection sequence.
It supports all RFB versions handshaking (3.3, 3.7 and 3.8) and will perform the
basic VNC security handshakes out of the box (everything found in `RFC6143`).
Advanced security selectors and handshakes are provided in separate crates.
