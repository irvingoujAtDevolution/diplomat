use alloc::format;
use alloc::vec::Vec;

use bitreader::BitReader;
use ironvnc_pdu::{cast_int, cast_length, Error, ErrorContext};

use crate::check_bitreader;
use crate::constants::{MVS_HUFF_TABLE_BITS_AC_LUMINANCE, MVS_HUFF_TABLE_VAL_AC_LUMINANCE, MVS_JPEG_TRANSPOSE_ORDER};

#[derive(Debug, PartialEq)]
pub struct HuffTable {
    pub bits: [u8; 17],
    pub values: Vec<u8>,
}

impl HuffTable {
    fn ac_luminance() -> Self {
        HuffTable {
            bits: MVS_HUFF_TABLE_BITS_AC_LUMINANCE,
            values: MVS_HUFF_TABLE_VAL_AC_LUMINANCE.to_vec(),
        }
    }
}

#[derive(Debug)]
pub struct DerivedTable {
    pub max_code: [i32; 18],
    pub val_offset: [i32; 17],
    pub huff_table: HuffTable,
    pub look_nbits: [u8; 256],
    pub look_sym: [u8; 256],
}

impl DerivedTable {
    pub fn new() -> Result<Self, Error> {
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
                if k > 256 {
                    return Err(Error::Other {
                        context: ErrorContext::new("Huff derived table creation failed"),
                    });
                }

                huffsize[k] = cast_length!(i, "Huff derived table", "huff size")?;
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
                    let huffcode_val: i32 = cast_length!(huffcode[j], "Huff derived table", "huff code")?;
                    let j: i32 = cast_length!(j, "Huff derived table", "al offset")?;
                    val_offset[i] = j - huffcode_val;
                }
                j += usize::from(*bit);
                max_code[i] = cast_length!(huffcode[j - 1], "Huff derived table", "max code")?;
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
                let mut lookbits: usize = cast_length!(huffcode[k] << (8 - j), "Huff derived table", "look bits")?;

                let crt = 1 << (8 - j);
                for _ in 0..crt {
                    look_nbits[lookbits] = cast_length!(j, "Huff derived table", "look nbits")?;
                    look_sym[lookbits] = huff_table.values[k];
                    lookbits += 1;
                }

                k += 1;
            }
        }

        Ok(Self {
            max_code,
            val_offset,
            huff_table,
            look_nbits,
            look_sym,
        })
    }

    pub fn expand_huff(&self, reader: &mut BitReader, count: usize, coeffs: &mut [i16]) -> Result<(), Error> {
        if coeffs.len() < 64 {
            return Err(Error::Other {
                context: ErrorContext::new("Derived table expand huff failed").with_reason(format!(
                    "Incoming coeffs len  is {}, but has to be at least 64",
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

    fn jpeg_huff_decode(&self, reader: &mut BitReader) -> Result<i32, Error> {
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
            *self.huff_table.values.get(index).ok_or(Error::Other {
                context: ErrorContext::new("Huff table values indexing failed")
                    .with_reason(format!("index:{index}, len: {}", self.huff_table.values.len())),
            })?
        };

        Ok(i32::from(value))
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn compare_mvs_derived_table_with_expected() {
        let expected = DerivedTable {
            max_code: [
                0, -1, 1, 4, 12, 28, 59, 123, 250, 506, 1018, 2041, 4087, -1, -1, 32704, 65534, 0xFFFFF,
            ],
            val_offset: [
                0, 0, 0, -2, -7, -20, -49, -109, -233, -484, -991, -2010, -4052, 0, 0, -32668, -65373,
            ],
            huff_table: HuffTable::ac_luminance(),
            look_nbits: [
                2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
                2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
                2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
                2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3,
                3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
                4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4,
                4, 4, 4, 4, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6, 6, 6, 6, 6, 6,
                6, 6, 7, 7, 7, 7, 7, 7, 7, 7, 8, 8, 8, 0, 0, 0, 0, 0,
            ],
            look_sym: [
                1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2,
                2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
                2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3,
                3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 17, 17, 17, 17, 17, 17, 17, 17, 17,
                17, 17, 17, 17, 17, 17, 17, 5, 5, 5, 5, 5, 5, 5, 5, 18, 18, 18, 18, 18, 18, 18, 18, 33, 33, 33, 33, 33,
                33, 33, 33, 49, 49, 49, 49, 65, 65, 65, 65, 6, 6, 19, 19, 81, 81, 97, 97, 7, 34, 113, 0, 0, 0, 0, 0,
            ],
        };

        let actual = DerivedTable::new().unwrap();

        assert_eq!(expected.max_code, actual.max_code);
        assert_eq!(expected.val_offset, actual.val_offset);
        assert_eq!(expected.huff_table, actual.huff_table);
        assert_eq!(expected.look_nbits, actual.look_nbits);
        assert_eq!(expected.look_sym, actual.look_sym);
    }
}
