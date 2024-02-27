// https://github.com/ultravnc/UltraVNC/blob/bc957a43ed6c54a26446e5c852ecd05052829398/winvnc/winvnc/VirtualDisplay.h#L31
#[derive(Copy, Clone)]
pub enum UltraDisplayMode {
    Display = 0,
    Virtual = 1,
    Extend = 2,
    ExtendOnly = 3,
}

impl UltraDisplayMode {
    pub fn as_u32(self) -> u32 {
        self as u32
    }
}
