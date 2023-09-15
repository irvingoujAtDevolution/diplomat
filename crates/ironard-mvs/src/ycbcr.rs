use alloc::vec::Vec;

use ironvnc_graphics::Color;
use ironvnc_pdu::{cast_int, ensure_size, Error};

use crate::constants::{MVS_CB_B_TAB, MVS_CB_G_TAB, MVS_CR_G_TAB, MVS_CR_R_TAB, MVS_Y_CB_CR_RANGE};
use crate::update_type::MVS_QUANTIZATION_SIZE;

#[derive(Debug, PartialEq, Clone, Copy)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct YCbCr {
    pub y: [i16; 64],
    pub cb: [i16; 64],
    pub cr: [i16; 64],
}

impl YCbCr {
    pub fn new(y: [i16; 64], cb: [i16; 64], cr: [i16; 64]) -> Self {
        Self { y, cb, cr }
    }

    pub fn into_rgb(self) -> Result<Vec<Color>, Error> {
        let mut pixels = Vec::with_capacity(self.y.len());
        let YCbCr { y, cb, cr } = self;

        for ((y, cb), cr) in y
            .into_iter()
            .map(i32::from)
            .zip(cb.into_iter().map(i32::from))
            .zip(cr.into_iter().map(i32::from))
        {
            let yp = y + 8192;

            let r = (((cr * 26345) >> 16) + cr + yp + 32) >> 6;
            let g = (((cr * 18734) >> 16) - cr + ((cb * -22554) >> 16) + yp + 32) >> 6;
            let b = (((cb * -14942) >> 16) + 2 * cb + yp + 32) >> 6;
            let color = Color {
                red: cast_int!(r.clamp(0, 255), "YCC to RGB", "red calculation")?,
                green: cast_int!(g.clamp(0, 255), "YCC to RGB", "green calculation")?,
                blue: cast_int!(b.clamp(0, 255), "YCC to RGB", "blue calculation")?,
            };

            pixels.push(color);
        }

        Ok(pixels)
    }

    pub fn inverse_dct(&self, luminance_multipliers: &[u16], chrominance_multipliers: &[u16]) -> Result<YCbCr, Error> {
        ensure_size!(name: "luminance multipliers", in: luminance_multipliers, size: MVS_QUANTIZATION_SIZE * 2);
        ensure_size!(name: "chrominance multipliers", in: chrominance_multipliers, size: MVS_QUANTIZATION_SIZE * 2);

        let luma_quant = luminance_multipliers.get(64..).unwrap();
        let chroma_quant = chrominance_multipliers.get(64..).unwrap();

        Ok(YCbCr {
            y: inverse_dct(luma_quant, &self.y)?,
            cb: inverse_dct(chroma_quant, &self.cb)?,
            cr: inverse_dct(chroma_quant, &self.cr)?,
        })
    }
}

impl Default for YCbCr {
    fn default() -> Self {
        YCbCr::new([0; 64], [0; 64], [0; 64])
    }
}

fn inverse_dct(quant: &[u16], coeff: &[i16; 64]) -> Result<[i16; 64], Error> {
    let sin1 = 12785f32;
    let cos1 = -1259f32;

    let cos2 = -4988f32;
    let sin2 = 25080f32;

    let cos4 = -19195f32;

    let sin5 = -11044f32;
    let cos5 = -29126f32;

    let mut buffer = [0i32; 64];

    for ((quant_offset, coeffs_offset), buffer_offset) in (0..8).zip(0..8).zip((0..64).step_by(8)) {
        let x0 = i32::from(coeff[coeffs_offset]) * i32::from(quant[quant_offset]);
        let x1 = i32::from(coeff[8 + coeffs_offset]) * i32::from(quant[8 + quant_offset]);
        let x2 = i32::from(coeff[8 * 2 + coeffs_offset]) * i32::from(quant[8 * 2 + quant_offset]);
        let x3 = i32::from(coeff[8 * 3 + coeffs_offset]) * i32::from(quant[8 * 3 + quant_offset]);
        let x4 = i32::from(coeff[8 * 4 + coeffs_offset]) * i32::from(quant[8 * 4 + quant_offset]);
        let x5 = i32::from(coeff[8 * 5 + coeffs_offset]) * i32::from(quant[8 * 5 + quant_offset]);
        let x6 = i32::from(coeff[8 * 6 + coeffs_offset]) * i32::from(quant[8 * 6 + quant_offset]);
        let x7 = i32::from(coeff[8 * 7 + coeffs_offset]) * i32::from(quant[8 * 7 + quant_offset]);

        /* reverse odd part */

        /* stage 1 */

        let mut a2 = x3 - x5; /* a2 = x3 - x5; */
        let mut a1 = x3 + x5; /* a1 = x3 + x5; */
        a1 = (((a1 as f32 * cos4).round() as i32) >> 16) + a1; /* a1 *= cos4; */
        a2 = ((a2 as f32 * cos4).round() as i32 >> 16) + a2; /* a2 *= cos4; */

        /* stage 2 */

        let b0 = x1 + a1; /* b0 = a0 + a1; */
        let b1 = x1 - a1; /* b1 = a0 - a1; */
        let b3 = x7 + a2; /* b3 = a3 + a2; */
        let b2 = x7 - a2; /* b2 = a3 - a2; */

        /* stage 3 */

        /* c0 = (b3 * cos1) - (b0 * sin1); */
        let c0 = (((b3 as f32 * cos1).round() as i32 >> 16) + b3) - ((b0 as f32 * sin1).round() as i32 >> 16);
        /* c3 = (b0 * cos1) + (b3 * sin1); */
        let c3 = (((b0 as f32 * cos1).round() as i32 >> 16) + b0) + ((b3 as f32 * sin1).round() as i32 >> 16);

        /* c1 = (b1 * sin5) - (b2 * cos5); */
        let c1 = (((b1 as f32 * sin5).round() as i32 >> 16) + b1) - (((b2 as f32 * cos5).round() as i32 >> 16) + b2);
        /* c2 = (b2 * sin5) + (b1 * cos5); */
        let c2 = (((b2 as f32 * sin5).round() as i32 >> 16) + b2) + (((b1 as f32 * cos5).round() as i32 >> 16) + b1);

        /* reverse even part */

        /* stage 2 */

        let mut a0 = x0 + x4; /* a0 = x0 + x4; */
        a1 = x0 - x4; /* a1 = x0 - x4; */
        a0 = ((a0 as f32 * cos4).round() as i32 >> 16) + a0; /* a0 *= cos4; */
        a1 = ((a1 as f32 * cos4).round() as i32 >> 16) + a1; /* a1 *= cos4; */

        /* a2 = (x6 * cos2) - (x2 * sin2); */
        a2 = (((x6 as f32 * cos2).round() as i32 >> 16) + x6) - ((x2 as f32 * sin2).round() as i32 >> 16);
        /* a3 = (x6 * sin2) + (x2 * cos2); */
        let a3 = ((x6 as f32 * sin2).round() as i32 >> 16) + (((x2 as f32 * cos2).round() as i32 >> 16) + x2);

        /* stage 3 */

        let b0 = a0 + a3; /* b0 = a0 + a3; */
        let b3 = a0 - a3; /* b3 = a0 - a3; */
        let b1 = a1 + a2; /* b1 = a1 + a2; */
        let b2 = a1 - a2; /* b2 = a1 - a2; */

        /* output stage */
        buffer[buffer_offset] = b0 + c3;
        buffer[7 + buffer_offset] = b0 - c3;
        buffer[1 + buffer_offset] = b2 + c1;
        buffer[6 + buffer_offset] = b2 - c1;
        buffer[2 + buffer_offset] = b1 + c2;
        buffer[5 + buffer_offset] = b1 - c2;
        buffer[4 + buffer_offset] = b3 + c0;
        buffer[3 + buffer_offset] = b3 - c0;
    }

    /* reverse rows */
    let mut output = [0i16; 64];

    for (buffer_offset, output_offset) in (0..8).zip(0..8) {
        let x0 = buffer[buffer_offset];
        let x1 = buffer[8 + buffer_offset];
        let x2 = buffer[8 * 2 + buffer_offset];
        let x3 = buffer[8 * 3 + buffer_offset];
        let x4 = buffer[8 * 4 + buffer_offset];
        let x5 = buffer[8 * 5 + buffer_offset];
        let x6 = buffer[8 * 6 + buffer_offset];
        let x7 = buffer[8 * 7 + buffer_offset];

        /* reverse odd part */

        /* stage 1 */

        let mut a1 = x3 + x5; /* a1 = x3 + x5; */
        let mut a2 = x3 - x5; /* a2 = x3 - x5; */
        a1 = ((a1 as f32 * cos4).round() as i32 >> 16) + a1; /* a1 *= cos4; */
        a2 = ((a2 as f32 * cos4).round() as i32 >> 16) + a2; /* a2 *= cos4; */

        /* stage 2 */

        let b0 = x1 + a1; /* b0 = a0 + a1; */
        let b1 = x1 - a1; /* b1 = a0 - a1; */
        let b3 = x7 + a2; /* b3 = a3 + a2; */
        let b2 = x7 - a2; /* b2 = a3 - a2; */

        /* stage 3 */

        /* c0 = (b3 * cos1) - (b0 * sin1); */
        let c0 = (((b3 as f32 * cos1).round() as i32 >> 16) + b3) - ((b0 as f32 * sin1).round() as i32 >> 16);
        /* c3 = (b0 * cos1) + (b3 * sin1); */
        let c3 = (((b0 as f32 * cos1).round() as i32 >> 16) + b0) + ((b3 as f32 * sin1).round() as i32 >> 16);

        /* c1 = (b1 * sin5) - (b2 * cos5); */
        let c1 = (((b1 as f32 * sin5).round() as i32 >> 16) + b1) - (((b2 as f32 * cos5).round() as i32 >> 16) + b2);
        /* c2 = (b2 * sin5) + (b1 * cos5); */
        let c2 = (((b2 as f32 * sin5).round() as i32 >> 16) + b2) + (((b1 as f32 * cos5).round() as i32 >> 16) + b1);

        /* reverse even part */

        /* stage 2 */

        let mut a0 = x0 + x4; /* a0 = x0 + x4; */
        a1 = x0 - x4; /* a1 = x0 - x4; */
        a0 = ((a0 as f32 * cos4).round() as i32 >> 16) + a0; /* a0 *= cos4; */
        a1 = ((a1 as f32 * cos4).round() as i32 >> 16) + a1; /* a1 *= cos4; */

        /* a2 = (x6 * cos2) - (x2 * sin2); */
        a2 = (((x6 as f32 * cos2).round() as i32 >> 16) + x6) - ((x2 as f32 * sin2).round() as i32 >> 16);
        /* a3 = (x6 * sin2) + (x2 * cos2); */
        let a3 = ((x6 as f32 * sin2).round() as i32 >> 16) + (((x2 as f32 * cos2).round() as i32 >> 16) + x2);

        /* stage 3 */

        let b0 = a0 + a3; /* b0 = a0 + a3; */
        let b3 = a0 - a3; /* b3 = a0 - a3; */
        let b1 = a1 + a2; /* b1 = a1 + a2; */
        let b2 = a1 - a2; /* b2 = a1 - a2; */

        /* output stage */
        // We need wrapping semantic here
        output[output_offset] = (b0 + c3) as i16;
        output[8 * 7 + output_offset] = (b0 - c3) as i16;
        output[8 + output_offset] = (b2 + c1) as i16;
        output[8 * 6 + output_offset] = (b2 - c1) as i16;
        output[8 * 2 + output_offset] = (b1 + c2) as i16;
        output[8 * 5 + output_offset] = (b1 - c2) as i16;
        output[8 * 4 + output_offset] = (b3 + c0) as i16;
        output[8 * 3 + output_offset] = (b3 - c0) as i16;
    }

    Ok(output)
}

pub fn ycc2_67bit_to_rgb(y: usize, cb: usize, cr: usize) -> Result<Color, Error> {
    let y: i32 = cast_int!(y, "YCC2 67bit to RGB", "y")?;
    let red_offset: usize = cast_int!(y + MVS_CR_R_TAB[cr] + 256, "YCC2 67bit to RGB", "red offset")?;
    let red = u16::from(MVS_Y_CB_CR_RANGE[red_offset]);

    let green_offset: usize = cast_int!(
        y + ((MVS_CB_G_TAB[cb] + MVS_CR_G_TAB[cr]) >> 16) + 256,
        "YCC2 67bit to RGB",
        "green offset"
    )?;
    let green = u16::from(MVS_Y_CB_CR_RANGE[green_offset]);

    let blue_offset: usize = cast_int!(y + MVS_CB_B_TAB[cb] + 256, "YCC2 67bit to RGB", "blue offset")?;
    let blue = u16::from(MVS_Y_CB_CR_RANGE[blue_offset]);

    Ok(Color { red, green, blue })
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;
    use crate::create_multiplier_table;

    #[test]
    fn ycc_to_rgb_convert() {
        let ycbcr = YCbCr {
            y: [
                7358, 5828, 4007, 3247, 3927, 5368, 6655, 7325, 5798, 3997, 1818, 869, 1699, 3607, 5467, 6524, 3976,
                1818, -834, -2027, -990, 1550, 4176, 5750, 3278, 935, -1958, -3264, -2092, 809, 3868, 5732, 4018, 1833,
                -842, -2006, -864, 1841, 4642, 6324, 5436, 3728, 1696, 907, 1860, 3842, 5730, 6790, 6602, 5473, 4224,
                3879, 4583, 5657, 6411, 6700, 7158, 6420, 5697, 5651, 6181, 6638, 6619, 6383,
            ],
            cb: [
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
            ],
            cr: [
                -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145,
                -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145,
                -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145,
                -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145,
            ],
        };

        let expected = [
            0xFFF0FF9B, 0xFFD8EE83, 0xFFBBD167, 0xFFB0C55B, 0xFFBAD066, 0xFFD1E77C, 0xFFE5FB90, 0xFFEFFF9B, 0xFFD7ED83,
            0xFFBBD167, 0xFF99AF45, 0xFF8AA036, 0xFF97AD43, 0xFFB5CB61, 0xFFD2E87E, 0xFFE3F98E, 0xFFBBD166, 0xFF99AF45,
            0xFF70861B, 0xFF5D7309, 0xFF6D8319, 0xFF95AB40, 0xFFBED46A, 0xFFD7EC82, 0xFFB0C65B, 0xFF8BA137, 0xFF5E740A,
            0xFF4A6000, 0xFF5C7208, 0xFF899F35, 0xFFB9CF65, 0xFFD6EC82, 0xFFBCD167, 0xFF99AF45, 0xFF70851B, 0xFF5D7309,
            0xFF6F851B, 0xFF9AAF45, 0xFFC5DB71, 0xFFE0F58B, 0xFFD2E87D, 0xFFB7CD63, 0xFF97AD43, 0xFF8BA136, 0xFF9AB045,
            0xFFB9CF64, 0xFFD6EC82, 0xFFE7FD92, 0xFFE4FA8F, 0xFFD2E87E, 0xFFBFD56A, 0xFFB9CF65, 0xFFC4DA70, 0xFFD5EB81,
            0xFFE1F78C, 0xFFE6FB91, 0xFFEDFF98, 0xFFE1F78D, 0xFFD6EC81, 0xFFD5EB81, 0xFFDDF389, 0xFFE5FA90, 0xFFE4FA90,
            0xFFE1F68C,
        ]
        .into_iter()
        .map(Color::from_xrgb)
        .collect::<Vec<Color>>();

        let actual = ycbcr.into_rgb().unwrap();
        assert_eq!(expected, actual);
    }

    #[test]
    fn invert_dct() {
        let ycrcb = YCbCr {
            y: [
                57, -16, 36, 8, 0, 0, 0, 0, -16, -2, 8, 0, 0, 0, 0, 0, 44, 10, -12, 0, 0, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            cb: [
                -44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            cr: [
                -2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
        };

        let expected = YCbCr {
            y: [
                7358, 5828, 4007, 3247, 3927, 5368, 6655, 7325, 5798, 3997, 1818, 869, 1699, 3607, 5467, 6524, 3976,
                1818, -834, -2027, -990, 1550, 4176, 5750, 3278, 935, -1958, -3264, -2092, 809, 3868, 5732, 4018, 1833,
                -842, -2006, -864, 1841, 4642, 6324, 5436, 3728, 1696, 907, 1860, 3842, 5730, 6790, 6602, 5473, 4224,
                3879, 4583, 5657, 6411, 6700, 7158, 6420, 5697, 5651, 6181, 6638, 6619, 6383,
            ],
            cb: [
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
                -3169, -3169, -3169, -3169, -3169, -3169, -3169, -3169,
            ],
            cr: [
                -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145,
                -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145,
                -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145,
                -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145, -145,
            ],
        };

        let chrominance_quantization = vec![
            0x09, 0x09, 0x0c, 0x17, 0x26, 0x31, 0x31, 0x31, 0x09, 0x0a, 0x0d, 0x21, 0x31, 0x31, 0x31, 31, 0x0c, 0x0d,
            0x1c, 0x31, 0x31, 0x31, 0x31, 0x31, 0x17, 0x21, 0x31, 0x31, 0x31, 0x31, 0x31, 31, 0x26, 0x31, 0x31, 0x31,
            0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31,
            0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 0x31, 31,
        ];

        let luminance_quantization = vec![
            0x08, 0x05, 0x05, 0x07, 0x0c, 0x0b, 0x0c, 0x10, 0x05, 0x06, 0x05, 0x05, 0x0d, 0x09, 0x09, 0x0b, 0x06, 0x06,
            0x07, 0x0c, 0x0a, 0x0a, 0x0b, 0x0e, 0x06, 0x08, 0x07, 0x0a, 0x0b, 0x0c, 0x11, 0x11, 0x08, 0x0b, 0x09, 0x0c,
            0x0f, 0x10, 0x11, 0x16, 0x0c, 0x0a, 0x08, 0x0d, 0x11, 0x14, 0x16, 0x1b, 0x0f, 0x11, 0x0e, 0x0f, 0x11, 0x16,
            0x1b, 0x20, 0x11, 0x0f, 0x10, 0x13, 0x16, 0x1b, 0x20, 0x25,
        ];

        let luminance_multipliers = create_multiplier_table(&luminance_quantization);
        let chrominance_multipliers = create_multiplier_table(&chrominance_quantization);

        let actual = ycrcb
            .inverse_dct(&luminance_multipliers, &chrominance_multipliers)
            .unwrap();
        assert_eq!(expected, actual);
    }
}
