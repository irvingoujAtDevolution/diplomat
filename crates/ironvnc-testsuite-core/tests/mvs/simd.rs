use wide::{i16x8, u8x16};

#[test]
fn unpack_low_u8() {
    let a = u8x16::from([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let b = u8x16::from([12, 11, 22, 13, 99, 15, 16, 17, 8, 19, 2, 21, 22, 3, 24, 127]);
    let c: [u8; 16] = ironard_mvs::ycbcr::unpack_low_u8(a, b).into();
    assert_eq!(c, [0, 12, 1, 11, 2, 22, 3, 13, 4, 99, 5, 15, 6, 16, 7, 17]);
}

#[test]
fn unpack_high_u8() {
    let a = u8x16::from([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);
    let b = u8x16::from([12, 11, 22, 13, 99, 15, 16, 17, 8, 19, 2, 21, 22, 3, 24, 127]);
    let c: [u8; 16] = ironard_mvs::ycbcr::unpack_high_u8(a, b).into();
    assert_eq!(c, [8, 8, 9, 19, 10, 2, 11, 21, 12, 22, 13, 3, 14, 24, 15, 127]);
}

#[test]
fn pack_i16_to_u8() {
    let a = i16x8::from([-1, 2, -3, 4, -5, 6, -7, 8]);
    let b = i16x8::from([9, 10, 11, 12, 13, -14, 15, -16]);
    let c: [u8; 16] = ironard_mvs::ycbcr::pack_i16_to_u8(a, b).into();
    assert_eq!(c, [0, 2, 0, 4, 0, 6, 0, 8, 9, 10, 11, 12, 13, 0, 15, 0]);
}

#[test]
fn mul_i16_keep_high() {
    let a = i16x8::from([1, 200, 300, 4568, -1, -2, -3, -4]);
    let b = i16x8::from([5, 600, 700, 8910, -15, -26, -37, 48]);
    let c: [i16; 8] = ironard_mvs::ycbcr::mul_i16_keep_high(a, b).into();
    assert_eq!(c, [0, 1, 3, 621, 0, 0, 0, -1]);
}
