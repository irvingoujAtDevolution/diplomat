#[diplomat::bridge]
pub mod ffi {
    use crate::error::ffi::{IronVncError, IronVncErrorKind};

    /// A snapshot of the remote pointer (cursor) sprite.
    ///
    /// Obtained from [`crate::session::ffi::Session::get_pointer_icon`]. The contents
    /// are a *clone* of the session's current pointer state — the session goes on
    /// mutating its own copy as the server sends new cursor pseudo-rects. Callers
    /// should fetch a fresh `PointerIcon` after every
    /// [`crate::session::event::ffi::SessionEventEnum::PointerIconChanged`] event to
    /// see updates.
    ///
    /// Pixels are stored as packed `RGBA8` (4 bytes per pixel, premultiplied alpha is
    /// **not** assumed — composite according to your renderer's blending mode).
    // Cloned RGBA cursor sprite; dispose when swapping icons.
    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct PointerIcon(pub ironvnc::graphics::PointerIcon);

    impl PointerIcon {
        /// Returns `true` when the pointer image has been received from the server
        /// and has non-zero dimensions. A fresh session starts with an invalid (empty)
        /// icon until the first cursor pseudo-rect is decoded.
        pub fn is_valid(&self) -> bool {
            self.0.is_valid()
        }

        #[diplomat::attr(auto, getter = "hotspot_x")]
        pub fn get_hotspot_x(&self) -> u16 {
            self.0.hotspot_x()
        }

        #[diplomat::attr(auto, getter = "hotspot_y")]
        pub fn get_hotspot_y(&self) -> u16 {
            self.0.hotspot_y()
        }

        #[diplomat::attr(auto, getter = "width")]
        pub fn get_width(&self) -> u16 {
            self.0.width()
        }

        #[diplomat::attr(auto, getter = "height")]
        pub fn get_height(&self) -> u16 {
            self.0.height()
        }

        /// Size in bytes of the RGBA8 pixel buffer (`width * height * 4`). Use this
        /// to size the byte buffer passed to [`PointerIcon::fill_pixels_rgba`]. Reads
        /// the actual buffer length rather than recomputing from `width * height`, so
        /// stays correct even if the icon is in a half-initialized state.
        #[diplomat::attr(auto, getter = "pixels_byte_len")]
        pub fn get_pixels_byte_len(&self) -> usize {
            self.0.pixels_rgba().len() * 4
        }

        /// Copies the RGBA8 pixel buffer into the caller-supplied byte slice. Each
        /// pixel takes four bytes in `R, G, B, A` order, top-left to bottom-right,
        /// row-major. Returns `BufferTooSmall` if `out.len() < get_pixels_byte_len()`.
        /// The unused tail of a larger slice is left untouched.
        pub fn fill_pixels_rgba(&self, out: &mut [u8]) -> Result<(), Box<IronVncError>> {
            use ironvnc::graphics::ComponentBytes as _;

            let bytes = self.0.pixels_rgba().as_bytes();
            if out.len() < bytes.len() {
                return Err(IronVncErrorKind::BufferTooSmall.into());
            }
            out[..bytes.len()].copy_from_slice(bytes);
            Ok(())
        }
    }
}
