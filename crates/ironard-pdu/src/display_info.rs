use alloc::vec::Vec;
use core::fmt::{Display, Formatter};

use ironvnc_core::{
    Decode, Encode, Encoding, EncodingId, Error, FindLength, Hint, PixelFormat, ReadCursor, StaticHint, WriteCursor,
    cast_length, check_fixed_part_size, check_size, ensure_fixed_part_size, ensure_size, float_eq, impl_pdu_pod,
};

#[derive(Debug, Clone, Copy)]
pub enum DisplayInfoPduHint {
    ArdDisplay,
    ArdDisplay2,
    ArdDisplayInfo,
    ArdDisplayInfo2,
}

impl Hint for DisplayInfoPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            DisplayInfoPduHint::ArdDisplay => "ArdDisplay",
            DisplayInfoPduHint::ArdDisplay2 => "ArdDisplay2",
            DisplayInfoPduHint::ArdDisplayInfo => "ArdDisplayInfo",
            DisplayInfoPduHint::ArdDisplayInfo2 => "ArdDisplayInfo2",
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdDisplay {
    pub display_flags: u32,
    pub pixel_format: PixelFormat,
}

impl_pdu_pod!(ArdDisplay);

impl StaticHint for ArdDisplay {
    const HINT: &'static dyn Hint = &DisplayInfoPduHint::ArdDisplay;
}

impl FindLength for ArdDisplay {
    const FIXED_PART_SIZE: usize = 4 /* display_flags */ + PixelFormat::SIZE;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for ArdDisplay {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            display_flags: src.read_u32(),
            pixel_format: PixelFormat::read(src)?,
        })
    }
}

impl Encode for ArdDisplay {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ArdDisplay encode", in: dst, size: self.frame_length());
        dst.write_u32(self.display_flags);
        self.pixel_format.write(dst);
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdDisplayInfo {
    pub width: u16,
    pub height: u16,
    pub version: u32,
    pub displays: Vec<ArdDisplay>,
}

impl_pdu_pod!(ArdDisplayInfo);

impl StaticHint for ArdDisplayInfo {
    const HINT: &'static dyn Hint = &DisplayInfoPduHint::ArdDisplayInfo;
}

impl FindLength for ArdDisplayInfo {
    const FIXED_PART_SIZE: usize = 2 /* width */ + 2 /* height */ + 4 /* version */ + 2 /* displays count */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);
        let _width = src.read_u16();
        let _height = src.read_u16();
        let _version = src.read_u32();
        let display_count = usize::from(src.read_u16());
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`ArdDisplay::FIXED_PART_SIZE` * u16::MAX = 1_310_700 which can't overflow usize"
        )]
        let displays_size = ArdDisplay::FIXED_PART_SIZE * display_count;
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`display_size` max value 1_310_700 if we add `Self::FIXED_PART_SIZE` to it doesn't overflow usize"
        )]
        let frame_length = Self::FIXED_PART_SIZE + displays_size;
        Ok(Some(frame_length))
    }
}

impl Decode<'_> for ArdDisplayInfo {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let width = src.read_u16();
        let height = src.read_u16();
        let version = src.read_u32();
        let display_count = usize::from(src.read_u16());
        let mut displays = Vec::with_capacity(display_count);
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`ArdDisplay::FIXED_PART_SIZE` * u16::MAX = 1_310_700 which can't overflow usize"
        )]
        let displays_size = ArdDisplay::FIXED_PART_SIZE * display_count;
        ensure_size!(in: src, size: displays_size);
        for _ in 0..display_count {
            displays.push(ArdDisplay::decode_cursor(src)?);
        }

        Ok(Self {
            width,
            height,
            version,
            displays,
        })
    }
}

impl Encode for ArdDisplayInfo {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ArdDisplayInfo encode", in: dst, size: self.frame_length());

        dst.write_u16(self.width);
        dst.write_u16(self.height);
        dst.write_u32(self.version);

        dst.write_u16(cast_length!(
            self.displays.len(),
            "ArdDisplayInfo encode",
            "displays count"
        )?);
        for display in self.displays.iter() {
            display.encode_cursor(dst)?
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let displays_size = self.displays.len().saturating_mul(ArdDisplay::FIXED_PART_SIZE);
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(displays_size);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl Encoding for ArdDisplayInfo {
    const ID: EncodingId = EncodingId::ARD_DISPLAY_INFO;

    const IS_PSEUDO: bool = true;

    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        ArdDisplayInfo::find_frame_length(bytes)
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdDisplay2 {
    pub backing_scale_factor: f64,
    pub scale_factor: f64,
    pub id: u32,
    pub top: u16,
    pub left: u16,
    pub bottom: u16,
    pub right: u16,
    pub backing_top: u16,
    pub backing_left: u16,
    pub backing_bottom: u16,
    pub backing_right: u16,
    pub flags: u32,
    pub pixel_format: PixelFormat,
}

impl ArdDisplay2 {
    // Say we select a resolution of 1920x1080 (HiDPI).
    // When you choose a HiDPI display mode,
    // this means that the backing store of each window and composited frame buffer is at 2x the logical resolution.
    // So the resolution is 3840x2160, but the UI looks like it's 1920x1080.
    // 2x is our backing scale factor.
    // A great article about it:
    // https://appleinsider.com/inside/macos/tips/what-is-display-scaling-on-mac-and-why-you-probably-shouldnt-worry-about-it.
    pub fn backing_width(&self) -> usize {
        debug_assert!(self.backing_left <= self.backing_right);
        usize::from(self.backing_right.saturating_sub(self.backing_left))
    }

    pub fn backing_height(&self) -> usize {
        debug_assert!(self.backing_top <= self.backing_bottom);
        usize::from(self.backing_bottom.saturating_sub(self.backing_top))
    }

    pub fn width(&self) -> usize {
        debug_assert!(self.left <= self.right);
        usize::from(self.right.saturating_sub(self.left))
    }
    pub fn height(&self) -> usize {
        debug_assert!(self.top <= self.bottom);
        usize::from(self.bottom.saturating_sub(self.top))
    }

    // The scale factor is the factor we need to adjust the mouse input for such a HiDPI display.
    // Considering that we have two times bigger resolution,
    // we need
    // to scale the mouse inputs with 0.5
    // to make the same distance moves with the mouse as the display isn't a HiDPI.
    // (Look at the comment above and remember that UI still looks like it's 1920x1080)
    // So the scale factor is 1 / backing scale factor.
    pub fn scale_factor(&self) -> f64 {
        1.0 / self.backing_scale_factor
    }
}

impl_pdu_pod!(ArdDisplay2);

impl StaticHint for ArdDisplay2 {
    const HINT: &'static dyn Hint = &DisplayInfoPduHint::ArdDisplay2;
}

impl FindLength for ArdDisplay2 {
    const FIXED_PART_SIZE: usize = 8 /* backing_scale_factor */ + 8 /* display_scale_factor */ + 4 /* display_id */ + 2 /* display_top */
        + 2 /* display_left */ + 2 /* display_button */ + 2 /* display_right */ + 2 /* backing_top */ + 2 /* backing_left */
        + 2 /* backing_bottom */ + 2 /* backing_right */ + 4 /* display_flags */
        + PixelFormat::SIZE;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for ArdDisplay2 {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(ArdDisplay2 {
            backing_scale_factor: src.read_f64(),
            scale_factor: src.read_f64(),
            id: src.read_u32(),
            top: src.read_u16(),
            left: src.read_u16(),
            bottom: src.read_u16(),
            right: src.read_u16(),
            backing_top: src.read_u16(),
            backing_left: src.read_u16(),
            backing_bottom: src.read_u16(),
            backing_right: src.read_u16(),

            flags: src.read_u32(),
            pixel_format: PixelFormat::read(src)?,
        })
    }
}

impl Encode for ArdDisplay2 {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ArdDisplay2 encode", in: dst, size: self.frame_length());

        dst.write_f64(self.backing_scale_factor);
        dst.write_f64(self.scale_factor);
        dst.write_u32(self.id);
        dst.write_u16(self.top);
        dst.write_u16(self.left);
        dst.write_u16(self.bottom);
        dst.write_u16(self.right);
        dst.write_u16(self.backing_top);
        dst.write_u16(self.backing_left);
        dst.write_u16(self.backing_bottom);
        dst.write_u16(self.backing_right);
        dst.write_u32(self.flags);
        self.pixel_format.write(dst);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

// we need to implement PartialEq manually for ArdDisplay2.
// When doing fuzzing round trip check, ArdDisplay2::backing_scale_factor(or ArdDisplay2::display_scale_factor) can be NaN,
// but comparing two NaN is always false so the test case never completes successfully
impl PartialEq for ArdDisplay2 {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            || self.top == other.top
            || self.left == other.left
            || self.bottom == other.bottom
            || self.right == other.right
            || self.backing_top == other.backing_bottom
            || self.backing_left == other.backing_left
            || self.backing_bottom == other.bottom
            || self.backing_right == other.backing_right
            || self.flags == other.flags
            || self.pixel_format == other.pixel_format
            || ((self.backing_scale_factor.is_nan() && other.scale_factor.is_nan()) // assume that two NaN is always equal
            || self.backing_scale_factor == other.scale_factor)
            || ((self.scale_factor.is_nan() && other.scale_factor.is_nan())
                || self.backing_scale_factor == other.scale_factor)
    }
}

// begin-no-coverage //
impl Display for ArdDisplay2 {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "ARD_DISPLAY_2(backing_scale={:.2} display_scale={:.2} display_id={} \
                            display_coords={{left={} top={} right={} bottom={}}} \
                            backing_coords={{left={} top={} right={} bottom={}}} \
                            flags={:#X})",
            self.backing_scale_factor,
            self.scale_factor,
            self.id,
            self.left,
            self.top,
            self.right,
            self.bottom,
            self.backing_left,
            self.backing_top,
            self.backing_right,
            self.backing_bottom,
            self.flags,
        )
    }
}
// end-no-coverage //

#[derive(Debug, PartialEq, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdDisplayInfo2 {
    pub version: u16,
    pub global_display_width: u16,
    pub global_display_height: u16,
    pub global_backing_width: u16,
    pub global_backing_height: u16,
    pub id: u32,
    pub flags: u32,
    pub displays: Vec<ArdDisplay2>,
}

impl ArdDisplayInfo2 {
    pub fn global_screen_scale_factor(&self) -> f64 {
        // If any of the sub-windows is scaled, the global screen gets scaled as well.
        if self
            .displays
            .iter()
            .any(|ard_display| float_eq!(ard_display.scale_factor(), 1.0))
        {
            0.5
        } else {
            1.0
        }
    }
}

impl_pdu_pod!(ArdDisplayInfo2);

impl StaticHint for ArdDisplayInfo2 {
    const HINT: &'static dyn Hint = &DisplayInfoPduHint::ArdDisplayInfo2;
}

impl FindLength for ArdDisplayInfo2 {
    const FIXED_PART_SIZE: usize = 2 /* version */ + 2 /* global_display_width */ + 2 /* global_display_height */
        + 2 /* global_backing_width */ + 2 /* global_backing_height */ + 4 /* display_id */ + 4 /* display_flags */
        + 2 /* displays count */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        check_fixed_part_size!(in: src);
        let _version = src.read_u16();
        let _global_display_width = src.read_u16();
        let _global_display_height = src.read_u16();
        let _global_backing_width = src.read_u16();
        let _global_backing_height = src.read_u16();

        let _display_id = src.read_u32();
        let _display_flags = src.read_u32();

        let display_count = usize::from(src.read_u16());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`ArdDisplay::FIXED_PART_SIZE` * u16::MAX = 3_669_960 which can't overflow usize"
        )]
        let displays_size = ArdDisplay2::FIXED_PART_SIZE * display_count;
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`display_size` max value 3_669_960 if we add `Self::FIXED_PART_SIZE` to it doesn't overflow usize"
        )]
        let frame_length = Self::FIXED_PART_SIZE + displays_size;
        Ok(Some(frame_length))
    }
}

impl Decode<'_> for ArdDisplayInfo2 {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let version = src.read_u16();
        let global_display_width = src.read_u16();
        let global_display_height = src.read_u16();
        let global_backing_width = src.read_u16();
        let global_backing_height = src.read_u16();

        let display_id = src.read_u32();
        let display_flags = src.read_u32();

        let display_count = usize::from(src.read_u16());
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`ArdDisplay::FIXED_PART_SIZE` * u16::MAX = 3_669_960 which can't overflow usize"
        )]
        let displays_size = ArdDisplay2::FIXED_PART_SIZE * display_count;
        ensure_size!(in: src, size: displays_size);
        let mut displays = Vec::with_capacity(display_count);
        for _ in 0..display_count {
            displays.push(ArdDisplay2::decode_cursor(src)?);
        }

        Ok(Self {
            version,
            global_display_width,
            global_display_height,
            global_backing_width,
            global_backing_height,
            id: display_id,
            flags: display_flags,
            displays,
        })
    }
}

impl Encode for ArdDisplayInfo2 {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ArdDisplayInfo2 encode", in: dst, size: self.frame_length());

        dst.write_u16(self.version);
        dst.write_u16(self.global_display_width);
        dst.write_u16(self.global_display_height);
        dst.write_u16(self.global_backing_width);
        dst.write_u16(self.global_backing_height);
        dst.write_u32(self.id);
        dst.write_u32(self.flags);

        dst.write_u16(cast_length!(
            self.displays.len(),
            "ArdDisplayInfo2 encode",
            "displays count"
        )?);

        for display in self.displays.iter() {
            display.encode_cursor(dst)?;
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length =
            Self::FIXED_PART_SIZE.saturating_add(self.displays.len().saturating_mul(ArdDisplay2::FIXED_PART_SIZE));
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

// begin-no-coverage //
impl Display for ArdDisplayInfo2 {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "ARD_DISPLAY_INFO_2(version={} display={}x{} backing={}x{} id={} flags={:#X}",
            self.version,
            self.global_display_width,
            self.global_display_height,
            self.global_backing_width,
            self.global_backing_height,
            self.id,
            self.flags,
        )?;

        for (idx, display) in self.displays.iter().enumerate() {
            write!(f, " {idx}:{display}")?;
        }

        write!(f, ")")?;

        Ok(())
    }
}
// end-no-coverage //

impl Encoding for ArdDisplayInfo2 {
    const ID: EncodingId = EncodingId::ARD_DISPLAY_INFO_2;

    const IS_PSEUDO: bool = true;

    const TAG_LENGTH: usize = 2;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u16(cast_length!(data.len(), "ArdDisplayInfo2", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes
            .split_first_chunk::<{ Self::TAG_LENGTH }>()
            .expect("`bytes` is checked to have at least Self::TAG_LENGTH bytes");

        let len = usize::from(u16::from_be_bytes(*tag));
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`len` max value is u16::MAX which if we add Self::TAG_LENGTH, can't overflow usize"
        )]
        let data_length = Self::TAG_LENGTH + len;
        Ok(Some(data_length))
    }
}
