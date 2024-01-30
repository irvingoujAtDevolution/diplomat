use wide::i16x8;

#[test]
fn mul_i16_keep_high() {
    let a = i16x8::from([1, 200, 300, 4568, -1, -2, -3, -4]);
    let b = i16x8::from([5, 600, 700, 8910, -15, -26, -37, 48]);
    let c: [i16; 8] = ironard_mvs::ycbcr::mul_i16_keep_high(a, b).into();
    assert_eq!(c, [0, 1, 3, 621, 0, 0, 0, -1]);
}
