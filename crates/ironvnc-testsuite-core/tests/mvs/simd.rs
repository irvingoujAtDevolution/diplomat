use wide::i16x8;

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
