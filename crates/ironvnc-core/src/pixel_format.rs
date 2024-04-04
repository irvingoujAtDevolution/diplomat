use crate::cursor::{ReadCursor, WriteCursor};
use crate::padding::Padding;
use crate::Error;

//= https://www.rfc-editor.org/rfc/rfc6143#section-7.4
//= type=implication
//# Currently bits-per-pixel
//# must be 8, 16, or 32.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(u8)]
pub enum BitsPerPixel {
    Bpp8 = 8,
    Bpp16 = 16,
    Bpp32 = 32,
}

impl BitsPerPixel {
    pub fn as_u8(&self) -> u8 {
        *self as u8
    }

    pub fn bytes_per_pixel(&self) -> u8 {
        self.as_u8() / 8
    }

    pub fn write(&self, dst: &mut WriteCursor<'_>) {
        dst.write_u8(self.as_u8());
    }

    pub fn read(src: &mut ReadCursor<'_>) -> Result<Self, &'static str> {
        match src.read_u8() {
            8 => Ok(Self::Bpp8),
            16 => Ok(Self::Bpp16),
            32 => Ok(Self::Bpp32),
            _ => Err("must be 8, 16, or 32"),
        }
    }
}

/// [PIXEL_FORMAT][rfc] data structure
///
/// # Considerations
///
/// - The biggest pixel depth commonly used in VNC today is 24 bits with 8-bit color components.
/// - Even with bits-per-pixel set to 32, the depth itself typically does not go beyond 24.
/// - Pixel depth should be the sum of bits used according to `red_max`, `green_max`, and `blue_max`.
/// - `red_max`, `green_max` and `blue_max` are ultimately treated as bit masks with consecutive `1`s only.
///   E.g.: `00000001`, `00000011`, `00000111`, etc.
/// - VNC "true color mode" is only enabled for 16 or 32 bpp, typically used along a color depth of 15, 16 or 24.
///   - Strictly speaking, only 24-bit depth is said to be "true color", 15/16-bit depths are called "high color".
///   - However, both "true color" and "high color" are enabled with the `true_color` flag of this structure.
///     This flag is used to specify that no color map (or palette) is required, i.e., the colors are encoded
///     directly into the framebuffer update rectangles.
///
/// References:
/// - <https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#representation-of-pixel-data>
/// - <https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#serverinit>
/// - <https://en.wikipedia.org/wiki/Color_depth>
///
/// [rfc]: https://www.rfc-editor.org/rfc/rfc6143#section-7.4
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct PixelFormat {
    pub bits_per_pixel: BitsPerPixel,
    pub depth: u8,
    pub big_endian: bool,
    pub true_color: bool,
    pub red_max: u16,
    pub green_max: u16,
    pub blue_max: u16,
    pub red_shift: u8,
    pub green_shift: u8,
    pub blue_shift: u8,
}

impl PixelFormat {
    pub const SIZE: usize = 16;

    pub const BPP32_COMMON: Self = PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 16,
        green_shift: 8,
        blue_shift: 0,
    };

    pub fn write(&self, dst: &mut WriteCursor<'_>) {
        self.bits_per_pixel.write(dst);

        dst.write_u8(self.depth);
        dst.write_u8(self.big_endian.into());
        dst.write_u8(self.true_color.into());

        dst.write_u16(self.red_max);
        dst.write_u16(self.green_max);
        dst.write_u16(self.blue_max);

        dst.write_u8(self.red_shift);
        dst.write_u8(self.green_shift);
        dst.write_u8(self.blue_shift);

        Padding::<3>::write(dst);
    }

    pub fn read(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_size!(name: "PixelFormat", in: src, size: Self::SIZE);

        let pixel_format = Self {
            bits_per_pixel: BitsPerPixel::read(src).map_err(|reason| Error::InvalidMessage {
                name: "PixelFormat",
                field: "bits-per-pixel",
                reason,
            })?,
            depth: src.read_u8(),
            big_endian: src.read_u8() != 0,
            true_color: src.read_u8() != 0,
            red_max: src.read_u16(),
            green_max: src.read_u16(),
            blue_max: src.read_u16(),
            red_shift: src.read_u8(),
            green_shift: src.read_u8(),
            blue_shift: src.read_u8(),
        };

        Padding::<3>::read(src);

        Ok(pixel_format)
    }
}
