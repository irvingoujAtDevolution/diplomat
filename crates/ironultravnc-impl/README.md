# IronUltraVNC

UltraVNC session preset and authentication methods implementation.

## Windows DSM plug-ins

Enable the `native-dsm` feature on Windows to load an existing UltraVNC-compatible DSM DLL through
`NativeDsmPlugin`, then supply it to `DsmRuntime`. The adapter validates the confirmed
`IDSMPlugin` and `IDSMIntegratedPlugin` ABI layouts, copies DLL-owned transform/restore buffers
before returning them to Rust, and exposes explicit reset and close lifecycle methods. The feature
is unavailable on non-Windows targets and does not load a DLL unless the host calls
`NativeDsmPlugin::load`.
