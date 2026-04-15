use alloc::format;

use bitreader::BitReader;
use ironvnc_core::{Error, ErrorContext, cast_int};

use crate::check_bitreader;
use crate::constants::{MVS_HUFF_TABLE_BITS_AC_LUMINANCE, MVS_HUFF_TABLE_VAL_AC_LUMINANCE, MVS_JPEG_TRANSPOSE_ORDER};

#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
#[derive(Debug, PartialEq)]
pub struct HuffTable {
    pub bits: [u8; 17],
    pub values: [u8; 162],
}

impl HuffTable {
    #[cfg_attr(
        not(feature = "internal"),
        expect(
            unreachable_pub,
            reason = "allowed to trigger when compiling without `internal` feature enabled"
        )
    )]
    pub const fn ac_luminance() -> Self {
        HuffTable {
            bits: MVS_HUFF_TABLE_BITS_AC_LUMINANCE,
            values: MVS_HUFF_TABLE_VAL_AC_LUMINANCE,
        }
    }
}

#[cfg_attr(
    not(feature = "internal"),
    expect(
        unreachable_pub,
        reason = "allowed to trigger when compiling without `internal` feature enabled"
    )
)]
#[derive(Debug)]
pub struct DerivedTable {
    pub max_code: [i32; 18],
    pub val_offset: [i32; 17],
    pub huff_table: HuffTable,
    pub look_nbits: [u8; 256],
    pub look_sym: [u8; 256],
}

impl DerivedTable {
    #[cfg_attr(
        not(feature = "internal"),
        expect(
            unreachable_pub,
            reason = "allowed to trigger when compiling without `internal` feature enabled"
        )
    )]
    #[cfg_attr(
        feature = "internal",
        expect(
            clippy::missing_panics_doc,
            reason = "this function creates a constant Huffman derived table,
        so it cannot panic if the implementation is correct"
        )
    )]
    pub fn new() -> Self {
        let huff_table = HuffTable::ac_luminance();

        let mut huffsize = [0u8; 257];
        let mut huffcode = [0u32; 257];

        let mut k = 0usize;
        let mut i = 1usize;
        let mut j = 1usize;

        loop {
            if j > usize::from(huff_table.bits[i]) {
                i += 1;
                j = 1;
            } else {
                debug_assert!(k <= 256, "Huff derived table creation failed");

                huffsize[k] = u8::try_from(i).expect("i < 17");
                k += 1;
                j += 1;
            }

            if i >= 17 {
                break;
            }
        }

        huffsize[k] = 0;

        k = 0;
        let mut code = 0u32;
        let mut si = huffsize[0];

        loop {
            loop {
                huffcode[k] = code;
                code += 1;
                k += 1;

                if huffsize[k] != si {
                    break;
                }
            }

            if huffsize[k] == 0 {
                break;
            }

            loop {
                code <<= 1;
                si += 1;

                if huffsize[k] == si {
                    break;
                }
            }

            if huffsize[k] == 0 {
                break;
            }
        }

        j = 0;
        let mut val_offset = [0i32; 17];
        let mut max_code = [0i32; 18];
        for (i, bit) in huff_table.bits.iter().enumerate().skip(1) {
            if *bit != 0 {
                {
                    let huffcode_val = i32::try_from(huffcode[j]).expect("huff code should fit into i32");
                    let j = i32::try_from(j).expect("al offset should fit into i32");
                    val_offset[i] = j - huffcode_val;
                }
                j += usize::from(*bit);
                max_code[i] = i32::try_from(huffcode[j - 1]).expect("max code should fit into i32");
            } else {
                max_code[i] = -1;
            }
        }

        max_code[17] = 0xFFFFF;

        k = 0;
        let mut look_nbits = [0u8; 256];
        let mut look_sym = [0u8; 256];
        for (j, bit) in huff_table.bits.iter().enumerate().skip(1).take(8) {
            for i in 1.. {
                if i > *bit {
                    break;
                }
                let mut lookbits = usize::try_from(huffcode[k] << (8 - j)).expect("look bits should fit into usize");

                let crt = 1 << (8 - j);
                for _ in 0..crt {
                    look_nbits[lookbits] = u8::try_from(j).expect("look nbits should fit into u8");
                    look_sym[lookbits] = huff_table.values[k];
                    lookbits += 1;
                }

                k += 1;
            }
        }

        Self {
            max_code,
            val_offset,
            huff_table,
            look_nbits,
            look_sym,
        }
    }

    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * The `coeffs` slice length is less than 64.
    /// * The [`Self::jpeg_huff_decode`] fails.
    /// * The [`BitReader::read_u32`] fails.
    /// * The integer casting fails.
    #[cfg_attr(
        not(feature = "internal"),
        expect(
            unreachable_pub,
            reason = "allowed to trigger when compiling without `internal` feature enabled"
        )
    )]
    pub fn expand_huff(&self, reader: &mut BitReader<'_>, count: usize, coeffs: &mut [i16]) -> Result<(), Error> {
        if coeffs.len() < 64 {
            return Err(Error::Other {
                context: ErrorContext::new("Derived table expand huff failed").with_reason(format!(
                    "Incoming coeffs len is {}, but has to be at least 64",
                    coeffs.len()
                )),
            });
        }

        let mut index = 0;
        while index < count {
            let value = self.jpeg_huff_decode(reader)?;

            let lo = value & 0xF;
            let hi: usize = cast_int!(value >> 4, "Derived table expand Huffman", "hi")?;
            let jpeg_transpose_order_index = if lo.is_positive() {
                let jpeg_transpose_order_index = index + hi;

                let bits: i32 = {
                    let lo: u8 = cast_int!(lo, "Derived table expand Huffman", "lo")?;
                    cast_int!(
                        check_bitreader!(reader.read_u32(lo)),
                        "Derived table expand Huffman",
                        "bits"
                    )?
                };

                let coeff: i16 = if bits < (1 << (lo - 1)) {
                    cast_int!(bits - (1 << lo) + 1, "Derived table expand Huffman", "coeff")?
                } else {
                    cast_int!(bits, "Derived table expand Huffman", "coeff")?
                };

                coeffs[MVS_JPEG_TRANSPOSE_ORDER[jpeg_transpose_order_index + 1]] = coeff;
                jpeg_transpose_order_index
            } else {
                if hi != 15 {
                    break;
                }

                index + 15
            };

            index = jpeg_transpose_order_index + 1;
        }

        Ok(())
    }

    fn jpeg_huff_decode(&self, reader: &mut BitReader<'_>) -> Result<i32, Error> {
        let sym: usize = usize::from(check_bitreader!(reader.peek_u8(8)));

        let nbits = self.look_nbits[sym];

        let value = if nbits != 0 {
            check_bitreader!(reader.skip(u64::from(nbits)));
            self.look_sym[sym]
        } else {
            let mut code = i32::from(check_bitreader!(reader.read_u16(9)));

            let mut max_code_index = 9;
            while code > self.max_code[max_code_index] {
                code <<= 1;
                code |= i32::from(check_bitreader!(reader.read_u8(1)));

                max_code_index += 1;
            }

            if max_code_index > 16 {
                return Err(Error::Other {
                    context: ErrorContext::new("Huff decoded exceeded max_code limit"),
                });
            }

            let index: usize = cast_int!(
                self.val_offset[max_code_index] + code,
                "Derived table JPEG Huffman decode",
                "index"
            )?;
            *self.huff_table.values.get(index).ok_or_else(|| Error::Other {
                context: ErrorContext::new("Huff table values indexing failed")
                    .with_reason(format!("index:{index}, len: {}", self.huff_table.values.len())),
            })?
        };

        Ok(i32::from(value))
    }
}

impl Default for DerivedTable {
    fn default() -> Self {
        Self::new()
    }
}
