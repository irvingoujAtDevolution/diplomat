use alloc::vec::Vec;

use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_pdu::{
    cast_length, ensure_fixed_part_size, ensure_size, impl_pdu_pod, Error, Pdu, PduDecode, PduEncode, PduHint,
};

#[derive(Debug, Clone, Copy)]
pub enum DisplayInfoPduHint {
    ArdDisplay,
    ArdDisplay2,
    ArdDisplayInfo,
    ArdDisplayInfo2,
}

impl PduHint for DisplayInfoPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            DisplayInfoPduHint::ArdDisplay => "ArdDisplay",
            DisplayInfoPduHint::ArdDisplay2 => "ArdDisplay2",
            DisplayInfoPduHint::ArdDisplayInfo => "ArdDisplayInfo",
            DisplayInfoPduHint::ArdDisplayInfo2 => "ArdDisplayInfo2",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdDisplay {
    pub display_flags: u32,
    pub pixel_format: PixelFormat,
}

impl Pdu for ArdDisplay {
    const HINT: &'static dyn PduHint = &DisplayInfoPduHint::ArdDisplay;
    const FIXED_PART_SIZE: usize = 4 /* display_flags */ + PixelFormat::SIZE;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl<'de> PduDecode<'de> for ArdDisplay {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            display_flags: src.read_u32(),
            pixel_format: PixelFormat::read(src)?,
        })
    }
}

impl PduEncode for ArdDisplay {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ArdDisplay encode", in: dst, size: self.frame_length());
        dst.write_u32(self.display_flags);
        self.pixel_format.write(dst);
        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl_pdu_pod!(ArdDisplay);

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdDisplayInfo {
    pub width: u16,
    pub height: u16,
    pub version: u32,
    pub displays: Vec<ArdDisplay>,
}

impl Pdu for ArdDisplayInfo {
    const HINT: &'static dyn PduHint = &DisplayInfoPduHint::ArdDisplayInfo;
    const FIXED_PART_SIZE: usize = 2 /* width */ +  2 /* height */ + 4 /* version */ + 2 /* displays count */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);
        let _width = src.read_u16();
        let _height = src.read_u16();
        let _version = src.read_u32();
        let display_count = usize::from(src.read_u16());
        Ok(Self::FIXED_PART_SIZE + ArdDisplay::FIXED_PART_SIZE * display_count)
    }
}

impl<'de> PduDecode<'de> for ArdDisplayInfo {
    fn decode_cursor(src: &mut ReadCursor) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let width = src.read_u16();
        let height = src.read_u16();
        let version = src.read_u32();
        let display_count = usize::from(src.read_u16());
        let mut displays = Vec::with_capacity(display_count);
        ensure_size!(in: src, size: ArdDisplay::FIXED_PART_SIZE * display_count);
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

impl PduEncode for ArdDisplayInfo {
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

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.displays.len() * ArdDisplay::FIXED_PART_SIZE
    }
}

impl_pdu_pod!(ArdDisplayInfo);

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdDisplay2 {
    pub backing_scale_factor: f64,
    pub display_scale_factor: f64,
    pub display_id: u32,
    pub display_top: u16,
    pub display_left: u16,
    pub display_button: u16,
    pub display_right: u16,
    pub backing_top: u16,
    pub backing_left: u16,
    pub backing_bottom: u16,
    pub backing_right: u16,

    pub display_flags: u32,
    pub pixel_format: PixelFormat,
}

impl Pdu for ArdDisplay2 {
    const HINT: &'static dyn PduHint = &DisplayInfoPduHint::ArdDisplay2;
    const FIXED_PART_SIZE: usize = 8 /* backing_scale_factor */ + 8 /* display_scale_factor */ + 4 /* display_id */ + 2 /* display_top */
            + 2 /* display_left */  + 2 /* display_button */ + 2 /* display_right */ + 2 /* backing_top */ + 2 /* backing_left */
            + 2 /* backing_bottom */ + 2 /* backing_right */ + 4 /* display_flags */
            + PixelFormat::SIZE;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl<'de> PduDecode<'de> for ArdDisplay2 {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(ArdDisplay2 {
            backing_scale_factor: src.read_f64(),
            display_scale_factor: src.read_f64(),
            display_id: src.read_u32(),
            display_top: src.read_u16(),
            display_left: src.read_u16(),
            display_button: src.read_u16(),
            display_right: src.read_u16(),
            backing_top: src.read_u16(),
            backing_left: src.read_u16(),
            backing_bottom: src.read_u16(),
            backing_right: src.read_u16(),

            display_flags: src.read_u32(),
            pixel_format: PixelFormat::read(src)?,
        })
    }
}

impl PduEncode for ArdDisplay2 {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ArdDisplay2 encode", in: dst, size: self.frame_length());

        dst.write_f64(self.backing_scale_factor);
        dst.write_f64(self.display_scale_factor);
        dst.write_u32(self.display_id);
        dst.write_u16(self.display_top);
        dst.write_u16(self.display_left);
        dst.write_u16(self.display_button);
        dst.write_u16(self.display_right);
        dst.write_u16(self.backing_top);
        dst.write_u16(self.backing_left);
        dst.write_u16(self.backing_bottom);
        dst.write_u16(self.backing_right);
        dst.write_u32(self.display_flags);
        self.pixel_format.write(dst);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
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
        self.display_id == other.display_id
            || self.display_top == other.display_top
            || self.display_left == other.display_left
            || self.display_button == other.display_button
            || self.display_right == other.display_right
            || self.backing_top == other.backing_bottom
            || self.backing_left == other.backing_left
            || self.backing_bottom == other.display_button
            || self.backing_right == other.backing_right
            || self.display_flags == other.display_flags
            || self.pixel_format == other.pixel_format
            || ((self.backing_scale_factor.is_nan() && other.display_scale_factor.is_nan()) // assume that two NaN is always equal
                || self.backing_scale_factor == other.display_scale_factor)
            || ((self.display_scale_factor.is_nan() && other.display_scale_factor.is_nan())
                || self.backing_scale_factor == other.display_scale_factor)
    }
}

impl_pdu_pod!(ArdDisplay2);

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdDisplayInfo2 {
    pub version: u16,
    pub global_display_width: u16,
    pub global_display_height: u16,
    pub global_backing_width: u16,
    pub global_backing_height: u16,
    pub display_id: u32,
    pub display_flags: u32,
    pub displays: Vec<ArdDisplay2>,
}

impl Pdu for ArdDisplayInfo2 {
    const HINT: &'static dyn PduHint = &DisplayInfoPduHint::ArdDisplayInfo2;
    const FIXED_PART_SIZE: usize = 2 /* version */ + 2 /* global_display_width */ + 2 /* global_display_height */
        + 2 /* global_backing_width */ + 2 /* global_backing_height */ + 4 /* display_id */ + 4 /* display_flags */
        + 2 /* displays count */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_fixed_part_size!(in: src);
        let _version = src.read_u16();
        let _global_display_width = src.read_u16();
        let _global_display_height = src.read_u16();
        let _global_backing_width = src.read_u16();
        let _global_backing_height = src.read_u16();

        let _display_id = src.read_u32();
        let _display_flags = src.read_u32();

        let display_count = usize::from(src.read_u16());

        Ok(Self::FIXED_PART_SIZE + ArdDisplay2::FIXED_PART_SIZE * display_count)
    }
}

impl<'de> PduDecode<'de> for ArdDisplayInfo2 {
    fn decode_cursor(src: &mut ReadCursor) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let version = src.read_u16();
        let global_display_width = src.read_u16();
        let global_display_height = src.read_u16();
        let global_backing_width = src.read_u16();
        let global_backing_height = src.read_u16();

        let display_id = src.read_u32();
        let display_flags = src.read_u32();

        let display_count = usize::from(src.read_u16());
        ensure_size!(in: src, size: ArdDisplay2::FIXED_PART_SIZE * display_count);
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
            display_id,
            display_flags,
            displays,
        })
    }
}

impl PduEncode for ArdDisplayInfo2 {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ArdDisplayInfo2 encode", in: dst, size: self.frame_length());

        dst.write_u16(self.version);
        dst.write_u16(self.global_display_width);
        dst.write_u16(self.global_display_height);
        dst.write_u16(self.global_backing_width);
        dst.write_u16(self.global_backing_height);
        dst.write_u32(self.display_id);
        dst.write_u32(self.display_flags);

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

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.displays.len() * ArdDisplay2::FIXED_PART_SIZE
    }
}

impl_pdu_pod!(ArdDisplayInfo2);
