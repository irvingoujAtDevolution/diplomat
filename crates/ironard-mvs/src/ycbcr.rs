use ironvnc_core::{cast_int, ensure_size, Error};
use ironvnc_graphics::{Img, RGB8};
use wide::{i16x8, u8x16};

use crate::constants::{MVS_CB_B_TAB, MVS_CB_G_TAB, MVS_CR_G_TAB, MVS_CR_R_TAB, MVS_Y_CB_CR_RANGE};
use crate::update_type::MVS_QUANTIZATION_SIZE;
use crate::MVS_TILE_SIZE;

#[derive(Debug)]
pub struct SimdConstants {
    simd_8192: i16x8,
    simd_26345: i16x8,
    simd_18734: i16x8,
    simd_22554: i16x8,
    simd_32: i16x8,
    simd_14942: i16x8,
    sin1: i16x8,
    cos1: i16x8,
    cos2: i16x8,
    sin2: i16x8,
    cos4: i16x8,
    sin5: i16x8,
    cos5: i16x8,
}

impl SimdConstants {
    pub fn new() -> Self {
        SimdConstants::default()
    }
}

impl Default for SimdConstants {
    fn default() -> Self {
        let simd_8192 = i16x8::splat(8192);
        let simd_26345 = i16x8::splat(26345);
        let simd_18734 = i16x8::splat(18734);
        let simd_22554 = i16x8::splat(-22554);
        let simd_32 = i16x8::splat(32);
        let simd_14942 = i16x8::splat(-14942);

        let sin1 = i16x8::splat(12785);
        let cos1 = i16x8::splat(-1259);
        let cos2 = i16x8::splat(-4988);
        let sin2 = i16x8::splat(25080);
        let cos4 = i16x8::splat(-19195);
        let sin5 = i16x8::splat(-11044);
        let cos5 = i16x8::splat(-29126);

        Self {
            simd_8192,
            simd_26345,
            simd_18734,
            simd_22554,
            simd_32,
            simd_14942,
            sin1,
            cos1,
            cos2,
            sin2,
            cos4,
            sin5,
            cos5,
        }
    }
}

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

    #[inline(always)]
    pub fn into_rgb(self, constants: &SimdConstants) -> Result<Img<[RGB8; 64]>, Error> {
        let mut pixels = [RGB8::default(); 64];

        for (((y, cb), cr), pixels_chunks) in self
            .y
            .chunks(16)
            .zip(self.cb.chunks(16))
            .zip(self.cr.chunks(16))
            .zip(pixels.chunks_mut(16))
        {
            let y1 = i16x8::from_slice_unaligned(&y[..8]);
            let y2 = i16x8::from_slice_unaligned(&y[8..]);

            let cb1 = i16x8::from_slice_unaligned(&cb[..8]);
            let cb2 = i16x8::from_slice_unaligned(&cb[8..]);

            let cr1 = i16x8::from_slice_unaligned(&cr[..8]);
            let cr2 = i16x8::from_slice_unaligned(&cr[8..]);

            // Y' = Y + 128
            // Yp = Y + 8192;
            let yp1 = y1 + constants.simd_8192;
            let yp2 = y2 + constants.simd_8192;

            // R = (Cr * 0.40200) + Cr + Y'
            // R = (((Cr * F_0_402) >> 16) + Cr + Yp + 32) >> 6;
            let r1 = mul_i16_keep_high(cr1, constants.simd_26345) + cr1 + yp1;
            let r2 = mul_i16_keep_high(cr2, constants.simd_26345) + cr2 + yp2;
            let shift = (r1 + constants.simd_32) >> 6;
            let r = u8x16::narrow_i16x8(shift, (r2 + constants.simd_32) >> 6);

            // G = (0.28586 * Cr) - Cr + (Cb * 0.34414) + Y'
            // G = ((((F_0_285 * Cr) >> 16) - Cr) + ((Cb * -F_0_344) >> 16) + Yp + 32) >> 6;
            let g1 =
                mul_i16_keep_high(cr1, constants.simd_18734) - cr1 + mul_i16_keep_high(cb1, constants.simd_22554) + yp1;
            let g2 =
                mul_i16_keep_high(cr2, constants.simd_18734) - cr2 + mul_i16_keep_high(cb2, constants.simd_22554) + yp2;
            let shift = (g1 + constants.simd_32) >> 6;
            let g = u8x16::narrow_i16x8(shift, (g2 + constants.simd_32) >> 6);

            // B = (0.22800 * Cb) + Cb + Cb + Y'
            // B = (((-F_0_228 * Cb) >> 16) + Cb + Cb + Yp + 32) >> 6;
            let b1 = mul_i16_keep_high(constants.simd_14942, cb1) + cb1 + cb1 + yp1;
            let b2 = mul_i16_keep_high(constants.simd_14942, cb2) + cb2 + cb2 + yp2;
            let b = u8x16::narrow_i16x8((b1 + constants.simd_32) >> 6, (b2 + constants.simd_32) >> 6);

            let g1 = u8x16::unpack_low(g, g);
            let g2 = u8x16::unpack_high(g, g);

            let br1 = u8x16::unpack_low(b, r);
            let br2 = u8x16::unpack_high(b, r);

            let l1 = u8x16::unpack_low(br1, g1);
            let h1 = u8x16::unpack_high(br1, g1);

            let l2 = u8x16::unpack_low(br2, g2);
            let h2 = u8x16::unpack_high(br2, g2);

            for (pack, pixels) in [l1, h1, l2, h2].iter().zip(pixels_chunks.chunks_mut(4)) {
                let pack = pack.as_array_ref();

                pixels[0] = RGB8::new(pack[2], pack[1], pack[0]);
                pixels[1] = RGB8::new(pack[6], pack[5], pack[4]);
                pixels[2] = RGB8::new(pack[10], pack[9], pack[8]);
                pixels[3] = RGB8::new(pack[14], pack[13], pack[12]);
            }
        }

        Ok(Img::new(pixels, MVS_TILE_SIZE, MVS_TILE_SIZE))
    }

    #[inline(always)]
    pub fn inverse_dct(
        &self,
        luminance_multipliers: &[i16],
        chrominance_multipliers: &[i16],
        constants: &SimdConstants,
    ) -> Result<YCbCr, Error> {
        ensure_size!(name: "luminance multipliers", in: luminance_multipliers, size: MVS_QUANTIZATION_SIZE * 2);
        ensure_size!(name: "chrominance multipliers", in: chrominance_multipliers, size: MVS_QUANTIZATION_SIZE * 2);

        let luma_quant = luminance_multipliers.get(64..).unwrap();
        let chroma_quant = chrominance_multipliers.get(64..).unwrap();

        Ok(YCbCr {
            y: inverse_dct(luma_quant, &self.y[..], constants)?,
            cb: inverse_dct(chroma_quant, &self.cb[..], constants)?,
            cr: inverse_dct(chroma_quant, &self.cr[..], constants)?,
        })
    }
}

impl Default for YCbCr {
    fn default() -> Self {
        YCbCr::new([0; 64], [0; 64], [0; 64])
    }
}

#[inline(always)]
fn inverse_dct(quant: &[i16], coeff: &[i16], constants: &SimdConstants) -> Result<[i16; 64], Error> {
    use wide::i16x8;

    let i16x8_array_from_slice = |array: &[i16]| -> [i16x8; 8] {
        let mut tmp = [i16x8::new([0; 8]); 8];
        for (item, array) in tmp.iter_mut().zip(array.chunks(8)) {
            *item = i16x8::from_slice_unaligned(array);
        }

        tmp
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
    a1 = mul_i16_keep_high(a1, constants.cos4) + a1; /* a1 *= cos4; */
    a2 = mul_i16_keep_high(a2, constants.cos4) + a2; /* a2 *= cos4; */

    /* stage 2 */

    let b0 = x1 + a1; /* b0 = a0 + a1; */
    let b1 = x1 - a1; /* b1 = a0 - a1; */
    let b3 = x7 + a2; /* b3 = a3 + a2; */
    let b2 = x7 - a2; /* b2 = a3 - a2; */

    /* stage 3 */

    /* c0 = (b3 * cos1) - (b0 * sin1); */
    let c0 = (mul_i16_keep_high(b3, constants.cos1) + b3) - mul_i16_keep_high(b0, constants.sin1);
    /* c3 = (b0 * cos1) + (b3 * sin1); */
    let c3 = (mul_i16_keep_high(b0, constants.cos1) + b0) + mul_i16_keep_high(b3, constants.sin1);

    /* c1 = (b1 * sin5) - (b2 * cos5); */
    let c1 = (mul_i16_keep_high(b1, constants.sin5) + b1) - (mul_i16_keep_high(b2, constants.cos5) + b2);
    /* c2 = (b2 * sin5) + (b1 * cos5); */
    let c2 = (mul_i16_keep_high(b2, constants.sin5) + b2) + (mul_i16_keep_high(b1, constants.cos5) + b1);

    /* reverse even part */

    /* stage 2 */

    let a0 = x0 + x4; /* a0 = x0 + x4; */
    a1 = x0 - x4; /* a1 = x0 - x4; */

    let a0 = mul_i16_keep_high(a0, constants.cos4) + a0; /* a0 *= cos4; */
    a1 = mul_i16_keep_high(a1, constants.cos4) + a1; /* a1 *= cos4; */

    /* a2 = (x6 * cos2) - (x2 * sin2); */
    a2 = (mul_i16_keep_high(x6, constants.cos2) + x6) - mul_i16_keep_high(x2, constants.sin2);
    /* a3 = (x6 * sin2) + (x2 * cos2); */
    let a3 = mul_i16_keep_high(x6, constants.sin2) + (mul_i16_keep_high(x2, constants.cos2) + x2);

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
    a1 = mul_i16_keep_high(a1, constants.cos4) + a1; /* a1 *= cos4; */
    a2 = mul_i16_keep_high(a2, constants.cos4) + a2; /* a2 *= cos4; */

    /* stage 2 */

    let b0 = x1 + a1; /* b0 = a0 + a1; */
    let b1 = x1 - a1; /* b1 = a0 - a1; */
    let b3 = x7 + a2; /* b3 = a3 + a2; */
    let b2 = x7 - a2; /* b2 = a3 - a2; */

    /* stage 3 */

    /* c0 = (b3 * cos1) - (b0 * sin1); */
    let c0 = (mul_i16_keep_high(b3, constants.cos1) + b3) - mul_i16_keep_high(b0, constants.sin1);
    /* c3 = (b0 * cos1) + (b3 * sin1); */
    let c3 = (mul_i16_keep_high(b0, constants.cos1) + b0) + mul_i16_keep_high(b3, constants.sin1);

    /* c1 = (b1 * sin5) - (b2 * cos5); */
    let c1 = (mul_i16_keep_high(b1, constants.sin5) + b1) - (mul_i16_keep_high(b2, constants.cos5) + b2);
    /* c2 = (b2 * sin5) + (b1 * cos5); */
    let c2 = (mul_i16_keep_high(b2, constants.sin5) + b2) + (mul_i16_keep_high(b1, constants.cos5) + b1);

    /* reverse even part */

    /* stage 2 */

    let mut a0 = x0 + x4; /* a0 = x0 + x4; */
    a1 = x0 - x4; /* a1 = x0 - x4; */
    a0 = mul_i16_keep_high(a0, constants.cos4) + a0; /* a0 *= cos4; */
    a1 = mul_i16_keep_high(a1, constants.cos4) + a1; /* a1 *= cos4; */

    /* a2 = (x6 * cos2) - (x2 * sin2); */
    a2 = (mul_i16_keep_high(x6, constants.cos2) + x6) - mul_i16_keep_high(x2, constants.sin2);
    /* a3 = (x6 * sin2) + (x2 * cos2); */
    let a3 = mul_i16_keep_high(x6, constants.sin2) + (mul_i16_keep_high(x2, constants.cos2) + x2);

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

/// Multiples two i16x8 and return the high part of intermediate i32x8
#[inline(always)]
pub fn mul_i16_keep_high(lhs: i16x8, rhs: i16x8) -> i16x8 {
    cfg_if::cfg_if! {
        if #[cfg(target_feature = "sse2")] {
            use safe_arch::m128i;
            i16x8::new(safe_arch::mul_i16_keep_high_m128i(m128i::from(lhs.to_array()), m128i::from(rhs.to_array())).into())
        } else if #[cfg(all(target_feature = "neon", target_arch = "aarch64"))] {
            use core::arch::aarch64::{vget_low_s16, vget_high_s16, vuzpq_u16, vmull_s16};
            use core::mem::transmute;

            let lhs_low = unsafe { vget_low_s16(transmute(lhs)) };
            let rhs_low = unsafe { vget_low_s16(transmute(rhs)) };
            let low = unsafe { vmull_s16(lhs_low, rhs_low) };
            let lhs_high = unsafe { vget_high_s16(transmute(lhs)) };
            let rhs_high = unsafe { vget_high_s16(transmute(rhs)) };
            let high = unsafe { vmull_s16(lhs_high, rhs_high) };
            let out: [i16; 8] = unsafe { transmute(vuzpq_u16(transmute(low), transmute(high)).1) };
            i16x8::new(out)
        } else if #[cfg(target_feature = "simd128")] {
            use core::mem::transmute;
            use core::arch::wasm32::{v128, i32x4_extmul_low_i16x8, i32x4_extmul_high_i16x8, i16x8_shuffle};

            let lhs: v128 = unsafe { transmute(lhs) };
            let rhs: v128 = unsafe { transmute(rhs) };

            let low =  i32x4_extmul_low_i16x8(lhs, rhs);
            let high = i32x4_extmul_high_i16x8(lhs, rhs);

            let out: [i16; 8] = unsafe { transmute(i16x8_shuffle::<1, 3, 5, 7, 9, 11, 13, 15>(low, high)) };

            i16x8::new(out)
        } else {
            i16x8::new([
                ((i32::from(rhs.as_array_ref()[0]) * i32::from(lhs.as_array_ref()[0])) >> 16) as i16,
                ((i32::from(rhs.as_array_ref()[1]) * i32::from(lhs.as_array_ref()[1])) >> 16) as i16,
                ((i32::from(rhs.as_array_ref()[2]) * i32::from(lhs.as_array_ref()[2])) >> 16) as i16,
                ((i32::from(rhs.as_array_ref()[3]) * i32::from(lhs.as_array_ref()[3])) >> 16) as i16,
                ((i32::from(rhs.as_array_ref()[4]) * i32::from(lhs.as_array_ref()[4])) >> 16) as i16,
                ((i32::from(rhs.as_array_ref()[5]) * i32::from(lhs.as_array_ref()[5])) >> 16) as i16,
                ((i32::from(rhs.as_array_ref()[6]) * i32::from(lhs.as_array_ref()[6])) >> 16) as i16,
                ((i32::from(rhs.as_array_ref()[7]) * i32::from(lhs.as_array_ref()[7])) >> 16) as i16,
            ])
        }
    }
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
