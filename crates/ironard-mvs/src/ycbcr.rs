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

    pub fn inverse_dct(&self, luminance_multipliers: &[i16], chrominance_multipliers: &[i16]) -> Result<YCbCr, Error> {
        ensure_size!(name: "luminance multipliers", in: luminance_multipliers, size: MVS_QUANTIZATION_SIZE * 2);
        ensure_size!(name: "chrominance multipliers", in: chrominance_multipliers, size: MVS_QUANTIZATION_SIZE * 2);

        let luma_quant = luminance_multipliers.get(64..).unwrap();
        let chroma_quant = chrominance_multipliers.get(64..).unwrap();

        Ok(YCbCr {
            y: inverse_dct(luma_quant, &self.y[..])?,
            cb: inverse_dct(chroma_quant, &self.cb[..])?,
            cr: inverse_dct(chroma_quant, &self.cr[..])?,
        })
    }
}

impl Default for YCbCr {
    fn default() -> Self {
        YCbCr::new([0; 64], [0; 64], [0; 64])
    }
}

fn inverse_dct(quant: &[i16], coeff: &[i16]) -> Result<[i16; 64], Error> {
    use wide::{i16x8, i32x8};

    let sin1 = i16x8::splat(12785);
    let cos1 = i16x8::splat(-1259);

    let cos2 = i16x8::splat(-4988);
    let sin2 = i16x8::splat(25080);

    let cos4 = i16x8::splat(-19195);

    let sin5 = i16x8::splat(-11044);
    let cos5 = i16x8::splat(-29126);

    let i16x8_array_from_slice = |array: &[i16]| -> [i16x8; 8] {
        let mut tmp = [i16x8::new([0; 8]); 8];
        for (item, array) in tmp.iter_mut().zip(array.chunks(8)) {
            *item = i16x8::from_slice_unaligned(array);
        }

        tmp
    };

    // This function behaves exactly like _mm_mulhi_epi16(see https://doc.rust-lang.org/beta/core/arch/x86_64/fn._mm_mulhi_epi16.html).
    let i16x8_mul_hi_16 = |first: i16x8, second: i16x8| -> i16x8 {
        i16x8::from_i32x8_truncate((i32x8::from_i16x8(first) * i32x8::from_i16x8(second)) >> 16)
    };

    let x = i16x8_array_from_slice(coeff);
    let q = i16x8_array_from_slice(quant);

    let x0 = x[0] * q[0];
    let x1 = x[1] * q[1];
    let x2 = x[2] * q[2];
    let x3 = x[3] * q[3];
    let x4 = x[4] * q[4];
    let x5 = x[5] * q[5];
    let x6 = x[6] * q[6];
    let x7 = x[7] * q[7];

    let mut a2 = x3 - x5; /* a2 = x3 - x5; */
    let mut a1 = x3 + x5; /* a1 = x3 + x5; */
    a1 = i16x8_mul_hi_16(a1, cos4) + a1; /* a1 *= cos4; */
    a2 = i16x8_mul_hi_16(a2, cos4) + a2; /* a2 *= cos4; */

    /* stage 2 */

    let b0 = x1 + a1; /* b0 = a0 + a1; */
    let b1 = x1 - a1; /* b1 = a0 - a1; */
    let b3 = x7 + a2; /* b3 = a3 + a2; */
    let b2 = x7 - a2; /* b2 = a3 - a2; */

    /* stage 3 */

    /* c0 = (b3 * cos1) - (b0 * sin1); */
    let c0 = (i16x8_mul_hi_16(b3, cos1) + b3) - i16x8_mul_hi_16(b0, sin1);
    /* c3 = (b0 * cos1) + (b3 * sin1); */
    let c3 = (i16x8_mul_hi_16(b0, cos1) + b0) + i16x8_mul_hi_16(b3, sin1);

    /* c1 = (b1 * sin5) - (b2 * cos5); */
    let c1 = (i16x8_mul_hi_16(b1, sin5) + b1) - (i16x8_mul_hi_16(b2, cos5) + b2);
    /* c2 = (b2 * sin5) + (b1 * cos5); */
    let c2 = (i16x8_mul_hi_16(b2, sin5) + b2) + (i16x8_mul_hi_16(b1, cos5) + b1);

    /* reverse even part */

    /* stage 2 */

    let a0 = x0 + x4; /* a0 = x0 + x4; */
    a1 = x0 - x4; /* a1 = x0 - x4; */

    let a0 = i16x8_mul_hi_16(a0, cos4) + a0; /* a0 *= cos4; */
    a1 = i16x8_mul_hi_16(a1, cos4) + a1; /* a1 *= cos4; */

    /* a2 = (x6 * cos2) - (x2 * sin2); */
    a2 = (i16x8_mul_hi_16(x6, cos2) + x6) - i16x8_mul_hi_16(x2, sin2);
    /* a3 = (x6 * sin2) + (x2 * cos2); */
    let a3 = i16x8_mul_hi_16(x6, sin2) + (i16x8_mul_hi_16(x2, cos2) + x2);

    /* stage 3 */

    let b0 = a0 + a3; /* b0 = a0 + a3; */
    let b3 = a0 - a3; /* b3 = a0 - a3; */
    let b1 = a1 + a2; /* b1 = a1 + a2; */
    let b2 = a1 - a2; /* b2 = a1 - a2; */

    let y0 = b0 + c3;
    let y7 = b0 - c3;
    let y1 = b2 + c1;
    let y6 = b2 - c1;
    let y2 = b1 + c2;
    let y5 = b1 - c2;
    let y4 = b3 + c0;
    let y3 = b3 - c0;

    let [x0, x1, x2, x3, x4, x5, x6, x7] = i16x8::transpose([y0, y1, y2, y3, y4, y5, y6, y7]);

    /* reverse rows */

    /* reverse odd part */

    /* stage 1 */

    let mut a1 = x3 + x5; /* a1 = x3 + x5; */
    let mut a2 = x3 - x5; /* a2 = x3 - x5; */
    a1 = i16x8_mul_hi_16(a1, cos4) + a1; /* a1 *= cos4; */
    a2 = i16x8_mul_hi_16(a2, cos4) + a2; /* a2 *= cos4; */

    /* stage 2 */

    let b0 = x1 + a1; /* b0 = a0 + a1; */
    let b1 = x1 - a1; /* b1 = a0 - a1; */
    let b3 = x7 + a2; /* b3 = a3 + a2; */
    let b2 = x7 - a2; /* b2 = a3 - a2; */

    /* stage 3 */

    /* c0 = (b3 * cos1) - (b0 * sin1); */
    let c0 = (i16x8_mul_hi_16(b3, cos1) + b3) - i16x8_mul_hi_16(b0, sin1);
    /* c3 = (b0 * cos1) + (b3 * sin1); */
    let c3 = (i16x8_mul_hi_16(b0, cos1) + b0) + i16x8_mul_hi_16(b3, sin1);

    /* c1 = (b1 * sin5) - (b2 * cos5); */
    let c1 = (i16x8_mul_hi_16(b1, sin5) + b1) - (i16x8_mul_hi_16(b2, cos5) + b2);
    /* c2 = (b2 * sin5) + (b1 * cos5); */
    let c2 = (i16x8_mul_hi_16(b2, sin5) + b2) + (i16x8_mul_hi_16(b1, cos5) + b1);

    /* reverse even part */

    /* stage 2 */

    let mut a0 = x0 + x4; /* a0 = x0 + x4; */
    a1 = x0 - x4; /* a1 = x0 - x4; */
    a0 = i16x8_mul_hi_16(a0, cos4) + a0; /* a0 *= cos4; */
    a1 = i16x8_mul_hi_16(a1, cos4) + a1; /* a1 *= cos4; */

    /* a2 = (x6 * cos2) - (x2 * sin2); */
    a2 = (i16x8_mul_hi_16(x6, cos2) + x6) - i16x8_mul_hi_16(x2, sin2);
    /* a3 = (x6 * sin2) + (x2 * cos2); */
    let a3 = i16x8_mul_hi_16(x6, sin2) + (i16x8_mul_hi_16(x2, cos2) + x2);

    /* stage 3 */

    let b0 = a0 + a3; /* b0 = a0 + a3; */
    let b3 = a0 - a3; /* b3 = a0 - a3; */
    let b1 = a1 + a2; /* b1 = a1 + a2; */
    let b2 = a1 - a2; /* b2 = a1 - a2; */

    /* output stage */

    let y0 = b0 + c3;
    let y7 = b0 - c3;
    let y1 = b2 + c1;
    let y6 = b2 - c1;
    let y2 = b1 + c2;
    let y5 = b1 - c2;
    let y4 = b3 + c0;
    let y3 = b3 - c0;

    let mut output = [0i16; 64];
    for (y, output) in [y0, y1, y2, y3, y4, y5, y6, y7].into_iter().zip(output.chunks_mut(8)) {
        output.copy_from_slice(y.as_array_ref());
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
