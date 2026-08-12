#[diplomat::bridge]
pub mod ffi {
    /// An RFB encoding or pseudo-encoding identifier.
    #[diplomat::opaque]
    pub struct EncodingId(pub ironvnc::core::EncodingId);

    impl EncodingId {
        /// Construct an [`EncodingId`] from a raw `i32` value.
        pub fn from_i32(value: i32) -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::from_i32(value)))
        }

        /// Returns the numeric `i32` value of this encoding.
        #[diplomat::attr(auto, getter = "value")]
        pub fn as_i32(&self) -> i32 {
            self.0.as_i32()
        }

        // -- Well-known (non-pseudo) encoding constructors -- //

        // ARD encodings
        pub fn ard_avc() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ARD_AVC))
        }

        pub fn ard_mvs() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ARD_MVS))
        }

        pub fn zlib_halftone() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ZLIB_HALFTONE))
        }

        pub fn zlib_16gray() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ZLIB_16GRAY))
        }

        pub fn zlib_thousands() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ZLIB_THOUSANDS))
        }

        // NOTE: If we name it just `raw`, we hit the following error:
        // ` error CS0119: 'EncodingId.Raw()' is a method, which is not valid in the given context`
        pub fn raw_encoding() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::RAW))
        }

        // Common encodings
        pub fn copy_rect() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::COPY_RECT))
        }

        pub fn rre() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::RRE))
        }

        pub fn co_rre() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::CO_RRE))
        }

        pub fn hextile() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::HEXTILE))
        }

        pub fn zlib() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ZLIB))
        }

        pub fn tight() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::TIGHT))
        }

        pub fn zlibhex() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ZLIBHEX))
        }

        pub fn zrle() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ZRLE))
        }

        pub fn jpeg() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG))
        }

        pub fn open_h264() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::OPEN_H264))
        }

        pub fn tight_png() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::TIGHT_PNG))
        }

        // -- Well-known (pseudo) encoding constructors -- //

        pub fn cursor() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::CURSOR))
        }

        pub fn extended_desktop_size() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::EXTENDED_DESKTOP_SIZE))
        }

        pub fn extended_clipboard() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::EXTENDED_CLIPBOARD))
        }

        pub fn ard_display_info() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ARD_DISPLAY_INFO))
        }

        pub fn ard_display_info_2() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ARD_DISPLAY_INFO_2))
        }

        pub fn ard_cursor_image_alpha() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ARD_CURSOR_IMAGE_ALPHA))
        }

        pub fn ard_cursor_position() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::ARD_CURSOR_POSITION))
        }

        pub fn desktop_size() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::DESKTOP_SIZE))
        }

        pub fn continuous_updates() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::CONTINUOUS_UPDATES))
        }

        pub fn fence() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::FENCE))
        }

        pub fn desktop_name() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::DESKTOP_NAME))
        }

        pub fn last_rect() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::LAST_RECT))
        }

        pub fn jpeg_quality_level_0() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_0))
        }

        pub fn jpeg_quality_level_1() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_1))
        }

        pub fn jpeg_quality_level_2() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_2))
        }

        pub fn jpeg_quality_level_3() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_3))
        }

        pub fn jpeg_quality_level_4() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_4))
        }

        pub fn jpeg_quality_level_5() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_5))
        }

        pub fn jpeg_quality_level_6() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_6))
        }

        pub fn jpeg_quality_level_7() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_7))
        }

        pub fn jpeg_quality_level_8() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_8))
        }

        pub fn jpeg_quality_level_9() -> Box<EncodingId> {
            Box::new(EncodingId(ironvnc::core::EncodingId::JPEG_QUALITY_LEVEL_9))
        }
    }
}
