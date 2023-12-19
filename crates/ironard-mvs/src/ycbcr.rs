use alloc::vec::Vec;

use ironvnc_core::{cast_int, ensure_size, Error};
use ironvnc_graphics::{ImgVec, RGB8};

use crate::constants::{MVS_CB_B_TAB, MVS_CB_G_TAB, MVS_CR_G_TAB, MVS_CR_R_TAB, MVS_Y_CB_CR_RANGE};
use crate::update_type::MVS_QUANTIZATION_SIZE;
use crate::MVS_TILE_SIZE;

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

    pub fn into_rgb(self) -> Result<ImgVec<RGB8>, Error> {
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

            let red = cast_int!(r.clamp(0, 255), "YCC to RGB", "red calculation")?;
            let green = cast_int!(g.clamp(0, 255), "YCC to RGB", "green calculation")?;
            let blue = cast_int!(b.clamp(0, 255), "YCC to RGB", "blue calculation")?;

            let pixel = RGB8::new(red, green, blue);
            pixels.push(pixel);
        }

        Ok(ImgVec::new(pixels, MVS_TILE_SIZE, MVS_TILE_SIZE))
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

pub fn ycc2_67bit_to_rgb(y: usize, cb: usize, cr: usize) -> Result<RGB8, Error> {
    let y: i32 = cast_int!(y, "YCC2 67bit to RGB", "y")?;
    let red_offset: usize = cast_int!(y + MVS_CR_R_TAB[cr] + 256, "YCC2 67bit to RGB", "red offset")?;
    let red = MVS_Y_CB_CR_RANGE[red_offset];

    let green_offset: usize = cast_int!(
        y + ((MVS_CB_G_TAB[cb] + MVS_CR_G_TAB[cr]) >> 16) + 256,
        "YCC2 67bit to RGB",
        "green offset"
    )?;
    let green = MVS_Y_CB_CR_RANGE[green_offset];

    let blue_offset: usize = cast_int!(y + MVS_CB_B_TAB[cb] + 256, "YCC2 67bit to RGB", "blue offset")?;
    let blue = MVS_Y_CB_CR_RANGE[blue_offset];

    Ok(RGB8::new(red, green, blue))
}
