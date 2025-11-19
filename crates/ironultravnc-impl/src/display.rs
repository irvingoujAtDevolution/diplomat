// https://github.com/ultravnc/UltraVNC/blob/bc957a43ed6c54a26446e5c852ecd05052829398/winvnc/winvnc/VirtualDisplay.h#L31
#[derive(Copy, Clone)]
#[repr(u8)]
pub enum UltraDisplayMode {
    Display = 0,
    Virtual = 1,
    Extend = 2,
    ExtendOnly = 3,
}

impl UltraDisplayMode {
    #[expect(
        clippy::as_conversions,
        reason = "guarantees discriminant layout, and as is the only way to cast enum -> primitive"
    )]
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}
