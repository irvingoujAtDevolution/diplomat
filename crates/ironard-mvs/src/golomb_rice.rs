use alloc::format;

use bitreader::BitReader;
use ironvnc_core::{Error, ErrorContext, cast_int};

use super::check_bitreader;

fn read_leading_ones_count(reader: &mut BitReader<'_>) -> Result<usize, Error> {
    let mut count = 0;
    while check_bitreader!(reader.peek_bool(), "BitReader failed to peek a bool") {
        check_bitreader!(reader.skip(1), "BitReader failed to skip a bit");
        count += 1;
    }

    Ok(count)
}

/// # Errors
///
/// Returns an error in one of the following cases:
/// * The [`BitReader`] fails to read or skip bits.
/// * The leading ones count is more than 38.
/// * The integer casting fails.
#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
pub fn expand_dc_rice(reader: &mut BitReader<'_>) -> Result<i16, Error> {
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

/// # Errors
///
/// Returns an error in one of the following cases:
/// * The [`BitReader`] fails to read or skip bits.
/// * The leading ones count is more than 18.
/// * The integer casting fails.
#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
pub fn expand_ac_rice_low(reader: &mut BitReader<'_>) -> Result<i16, Error> {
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

/// # Errors
///
/// Returns an error in one of the following cases:
/// * The [`BitReader`] fails to read or skip bits.
/// * The leading ones count is more than 32.
/// * The integer casting fails.
#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
pub fn expand_ac_rice_high(reader: &mut BitReader<'_>) -> Result<i16, Error> {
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

/// # Errors
///
/// Returns an error in case the [`BitReader`] fails to read bits.
#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
pub fn expand_ac_special(reader: &mut BitReader<'_>, factor: i16, index: i16) -> Result<(u32, i16), Error> {
    let tp = u32::from(check_bitreader!(reader.read_u8(2)));

    let value = match tp {
        1 => {
            if check_bitreader!(reader.read_bool()) {
                let bits = i16::from(check_bitreader!(reader.read_u8(2)));
                let mut run = bits + 3;
                if bits == 3 {
                    while index + run < 64 {
                        let tmp = i16::from(check_bitreader!(reader.read_u8(3)));
                        run += tmp;

                        if tmp != 7 {
                            break;
                        }
                    }
                }

                run
            } else {
                0
            }
        }
        2 => factor,
        3 => -factor,
        _ => 0,
    };

    Ok((tp, value))
}
