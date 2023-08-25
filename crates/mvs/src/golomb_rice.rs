use alloc::format;

use bitreader::BitReader;
use ironvnc_pdu::{cast_int, Error, ErrorContext};

use super::check_bitreader;

fn read_leading_ones_count(reader: &mut BitReader) -> Result<usize, Error> {
    let mut count = 0;
    while check_bitreader!(reader.peek_bool(), "BitReader failed to peek a bool") {
        check_bitreader!(reader.skip(1), "BitReader failed to skip a bit");
        count += 1;
    }

    Ok(count)
}

pub fn expand_dc_rice(reader: &mut BitReader) -> Result<i16, Error> {
    let q = read_leading_ones_count(reader)?;
    check_bitreader!(reader.skip(1));

    let n = q + 1;
    if n >= 40 {
        return Err(Error::Other {
            context: ErrorContext::new("Expand DC rice failed")
                .with_reason(format!("n is {n}, but has to be less than 40")),
        });
    }

    let (r, mut i_val) = match q {
        0 => {
            let i_val = check_bitreader!(reader.read_bool(), "BitReader failed to read i val");

            let r = if i_val {
                usize::from(check_bitreader!(
                    reader.read_u8(1),
                    "BitReader failed to read r from 1 bit"
                ))
            } else {
                0usize
            };

            (r, i16::from(i_val))
        }
        1 => {
            let r = usize::from(check_bitreader!(
                reader.read_u8(2),
                "BitReader failed to read r from 2 bits"
            ));
            let i_val = cast_int!((r >> 1) + 2, "Expand DC rice", "i_val calculation")?;

            (r, i_val)
        }
        2 => {
            let r = usize::from(check_bitreader!(reader.read_u8(3), "BitReader failed r from 3 bits"));
            let i_val = cast_int!((r >> 1) + 4, "Expand DC rice", "i_val calculation")?;

            (r, i_val)
        }
        _ => {
            let r = usize::from(check_bitreader!(
                reader.read_u8(4),
                "BitReader failed to read r from 4 bits"
            ));
            let i_val = cast_int!(8 * (n - 3) + (r >> 1), "Expand DC rice", "i_val calculation")?;

            (r, i_val)
        }
    };

    if r & 1 != 0 {
        i_val *= -1;
    }

    Ok(i_val)
}

pub fn expand_ac_rice_low(reader: &mut BitReader) -> Result<i16, Error> {
    let mut lead_ones_count = read_leading_ones_count(reader)?;
    check_bitreader!(reader.skip(1));

    lead_ones_count += 1;

    if lead_ones_count >= 20 {
        return Err(Error::Other {
            context: ErrorContext::new("Expand AC rice low failed").with_reason(format!(
                "leading ones count is {lead_ones_count}, but has to be less than 20"
            )),
        });
    }

    let (r, mut i_val) = match lead_ones_count - 1 {
        0 => {
            let r = usize::from(check_bitreader!(
                reader.read_u8(2),
                "BitReader failed to read r value from 2 bits"
            ));
            let i_val = cast_int!((r >> 1) + 2, "Expand AC rice low", "i_val calculation")?;

            (r, i_val)
        }
        1 => {
            let r = usize::from(check_bitreader!(
                reader.read_u8(3),
                "BitReader failed to read r value from 3 bits"
            ));
            let i_val = cast_int!((r >> 1) + 4, "Expand AC rice low", "i_val calculation")?;

            (r, i_val)
        }
        _ => {
            let r = usize::from(check_bitreader!(
                reader.read_u8(4),
                "BitReader failed to read r value from 4 bits"
            ));
            let i_val = cast_int!(
                (r >> 1) + (8 * (lead_ones_count - 2)),
                "Expand AC rice low",
                "i_val calculation"
            )?;

            (r, i_val)
        }
    };

    if r & 1 != 0 {
        i_val *= -1;
    }

    Ok(i_val)
}

pub fn expand_ac_rice_high(reader: &mut BitReader) -> Result<i16, Error> {
    let mut lead_ones_count = read_leading_ones_count(reader)?;
    check_bitreader!(reader.skip(1));

    lead_ones_count += 1;

    if lead_ones_count >= 34 {
        return Err(Error::Other {
            context: ErrorContext::new("Expand AC rice low failed").with_reason(format!(
                "leading ones count  is {lead_ones_count}, but has to be less than 34"
            )),
        });
    }

    let (r, mut i_val) = if lead_ones_count > 4 {
        let r = usize::from(check_bitreader!(
            reader.read_u8(4),
            "BitReader failed to read r value from 4 bits"
        ));
        let i_val = cast_int!(
            (8 * lead_ones_count - 40) + (r >> 1) + 18,
            "Expand AC rice high",
            "i_val calculation"
        )?;
        (r, i_val)
    } else {
        let r = usize::from(check_bitreader!(
            reader.read_u8(3),
            "BitReader failed to read r value from 3 bits"
        ));
        let i_val = cast_int!(
            (4 * lead_ones_count - 4) + (r >> 1) + 2,
            "Expand AC rice high",
            "i_val calculation"
        )?;
        (r, i_val)
    };

    if r & 1 != 0 {
        i_val *= -1;
    }

    Ok(i_val)
}

pub fn expand_ac_special(reader: &mut BitReader, factor: u32, index: u32) -> Result<(u32, i16), Error> {
    let tp = u32::from(check_bitreader!(reader.read_u8(2)));

    let value = match tp {
        1 => {
            if check_bitreader!(reader.read_bool()) {
                let bits = u32::from(check_bitreader!(reader.read_u8(2)));
                let mut run = bits + 3;
                if bits == 3 {
                    while index + run < 64 {
                        let tmp = u32::from(check_bitreader!(reader.read_u8(3)));
                        run += tmp;

                        if tmp != 7 {
                            break;
                        }
                    }
                }

                cast_int!(run, "Expand AC special", "value cast")?
            } else {
                0
            }
        }
        2 => cast_int!(factor, "Expand AC special", "value cast")?,
        3 => {
            let val: i16 = cast_int!(factor, "Expand AC special", "value cast")?;
            -val
        }
        _ => 0,
    };

    Ok((tp, value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mvs_expand_dc_rice() {
        let bits = [0, 0, 0, 0];
        let mut bits_reader = BitReader::new(&bits);
        assert_eq!(expand_dc_rice(&mut bits_reader).unwrap(), 0);

        let bits = [0x1c, 0x3c, 0x1f, 0xff];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(3).unwrap();
        assert_eq!(expand_dc_rice(&mut bits_reader).unwrap(), -8);

        let bits = [0x1c_u8, 0x3c_u8, 0x1f_u8, 0xff_u8];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(11).unwrap();
        assert_eq!(expand_dc_rice(&mut bits_reader).unwrap(), 8);

        let bits = [0x1e, 0xc5, 0xff, 0x1e];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(3).unwrap();
        assert_eq!(expand_dc_rice(&mut bits_reader).unwrap(), 22);

        let bits = [0x1e, 0xc5, 0xff, 0x1e];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(3).unwrap();
        assert_eq!(expand_dc_rice(&mut bits_reader).unwrap(), 22);

        let bits = [0b10010000];
        let mut bits_reader = BitReader::new(&bits);
        assert_eq!(expand_dc_rice(&mut bits_reader).unwrap(), -2);

        let bits = [0b11001000];
        let mut bits_reader = BitReader::new(&bits);
        assert_eq!(expand_dc_rice(&mut bits_reader).unwrap(), 5);
    }

    #[test]
    fn mvs_expand_ac_rice_high() {
        let bits = [0x1e, 0xba, 0xfc, 0x0f];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(6).unwrap();
        assert_eq!(expand_ac_rice_high(&mut bits_reader).unwrap(), -8);

        let bits = [0xfc, 0x0f, 0xe8, 0xac];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(2).unwrap();
        assert_eq!(expand_ac_rice_high(&mut bits_reader).unwrap(), 18);
    }

    #[test]
    fn mvs_expand_ac_rice_low() {
        let bits = [0xac, 0xb0, 0xc0, 0x0d];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(1).unwrap();
        assert_eq!(expand_ac_rice_low(&mut bits_reader).unwrap(), 3);

        let bits = [0xac, 0xb0, 0xc0, 0x0d];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(5).unwrap();
        assert_eq!(expand_ac_rice_low(&mut bits_reader).unwrap(), 5);

        let bits = [0x1c, 0x9c, 0x95, 0x02];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(4).unwrap();
        assert_eq!(expand_ac_rice_low(&mut bits_reader).unwrap(), 10);
    }

    #[test]
    fn mvs_expand_ac_special() {
        let bits = [0x68, 0xc1, 0x1c, 0x91];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(6).unwrap();
        assert_eq!(expand_ac_special(&mut bits_reader, 0, 0).unwrap(), (0, 0));

        let bits = [0xc1, 0x1c, 0x91];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(7).unwrap();
        assert_eq!(expand_ac_special(&mut bits_reader, 2, 0).unwrap(), (2, 2));

        let bits = [0x47, 0xe6, 0x7c];
        let mut bits_reader = BitReader::new(&bits);
        bits_reader.skip(4).unwrap();
        assert_eq!(expand_ac_special(&mut bits_reader, 8, 25).unwrap(), (1, 12));
    }
}
