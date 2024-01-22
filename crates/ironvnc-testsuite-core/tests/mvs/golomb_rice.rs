use bitreader::BitReader;
use ironard_mvs::golomb_rice::{expand_ac_rice_high, expand_ac_rice_low, expand_ac_special, expand_dc_rice};
use rstest::rstest;

#[rstest]
#[case(vec![0, 0, 0, 0], 0, 0)]
#[case(vec![0x1c, 0x3c, 0x1f, 0xff], 3, -8)]
#[case(vec![0x1c, 0x3c, 0x1f, 0xff], 11, 8)]
#[case(vec![0x1e, 0xc5, 0xff, 0x1e], 3, 22)]
#[case(vec![0b10010000], 0, -2)]
fn mvs_expand_dc_rice(#[case] bits: Vec<u8>, #[case] skip_bits_count: u64, #[case] expected: i16) {
    let mut bits_reader = BitReader::new(&bits);
    bits_reader.skip(skip_bits_count).unwrap();
    assert_eq!(expand_dc_rice(&mut bits_reader).unwrap(), expected);
}

#[rstest]
#[case(vec![0x1e, 0xba, 0xfc, 0x0f], 6, -8)]
#[case(vec![0xfc, 0x0f, 0xe8, 0xac], 2, 18)]
fn mvs_expand_ac_rice_high(#[case] bits: Vec<u8>, #[case] skip_bits_count: u64, #[case] expected: i16) {
    let mut bits_reader = BitReader::new(&bits);
    bits_reader.skip(skip_bits_count).unwrap();
    assert_eq!(expand_ac_rice_high(&mut bits_reader).unwrap(), expected);
}

#[rstest]
#[case(vec![0xac, 0xb0, 0xc0, 0x0d], 1, 3)]
#[case(vec![0xac, 0xb0, 0xc0, 0x0d], 5, 5)]
#[case(vec![0x1c, 0x9c, 0x95, 0x02], 4, 10)]
fn mvs_expand_ac_rice_low(#[case] bits: Vec<u8>, #[case] skip_bits_count: u64, #[case] expected: i16) {
    let mut bits_reader = BitReader::new(&bits);
    bits_reader.skip(skip_bits_count).unwrap();
    assert_eq!(expand_ac_rice_low(&mut bits_reader).unwrap(), expected);
}

#[rstest]
#[case(vec![0x68, 0xc1, 0x1c, 0x91], 6, 0, 0, (0, 0))]
#[case(vec![0xc1, 0x1c, 0x91], 7, 2, 0, (2, 2))]
#[case(vec![0x47, 0xe6, 0x7c], 4, 8, 25, (1, 12))]
fn mvs_expand_ac_special(
    #[case] bits: Vec<u8>,
    #[case] skip_bits_count: u64,
    #[case] factor: i16,
    #[case] index: i16,
    #[case] expected: (u32, i16),
) {
    let mut bits_reader = BitReader::new(&bits);
    bits_reader.skip(skip_bits_count).unwrap();
    assert_eq!(expand_ac_special(&mut bits_reader, factor, index).unwrap(), expected);
}
