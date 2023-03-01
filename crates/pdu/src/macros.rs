//! Helper macros for PDU encoding and decoding
//!
//! Some are exported and available to external crates

#[macro_export]
macro_rules! ensure_size {
    (name: $name:expr, in: $buf:ident, size: $expected:expr) => {{
        let received = $buf.len();
        let expected = $expected;
        if !(received >= expected) {
            return Err($crate::Error::NotEnoughBytes {
                name: $name,
                received,
                expected,
            });
        }
    }};
    (in: $buf:ident, size: $expected:expr) => {{
        $crate::ensure_size!(name: Self::HINT.as_str(), in: $buf, size: $expected)
    }};
}

#[macro_export]
macro_rules! ensure_fixed_part_size {
    (in: $buf:ident) => {{
        $crate::ensure_size!(name: Self::HINT.as_str(), in: $buf, size: Self::FIXED_PART_SIZE)
    }};
}

#[macro_export]
macro_rules! cast_length {
    ($len:expr, $name:expr, $field:expr) => {{
        $len.try_into().map_err(|_| $crate::Error::InvalidMessage {
            name: $name,
            field: $field,
            reason: "too many elements",
        })
    }};
    ($len:expr, $field:expr) => {{
        $crate::cast_length!($len, Self::HINT.as_str(), $field)
    }};
}

/// Encodes a string length along its data. Useful helper when length and data are contiguous.
#[macro_export]
macro_rules! encode_string {
    ($buf:expr, $string:expr, $name:expr, $field:expr) => {{
        use bytes::BufMut as _;

        || -> Result<(), Error> {
            let length = $crate::cast_length!($string.len(), $name, $field)?;
            $buf.put_u32(length);
            $buf.put($string.as_bytes());
            Ok(())
        }()
    }};
    ($buf:expr, $string:expr, $field:expr) => {{
        $crate::encode_string!($buf, $string, Self::HINT.as_str(), $field)
    }};
}

/// Decodes a string length along its data. Useful helper when length and data are contiguous.
#[macro_export]
macro_rules! decode_string {
    ($buf:ident, $name:expr, $field:expr) => {{
        use bytes::{Buf as _, Bytes};

        || -> Result<Bytes, Error> {
            $crate::ensure_size!(name: $name, in: $buf, size: 4);
            let length: usize = cast_length!($buf.get_u32(), $name, $field)?;
            $crate::ensure_size!(name: $name, in: $buf, size: length);
            Ok($buf.split_to(length))
        }().map(Into::into)
    }};
    ($buf:ident, $field:expr) => {{
        $crate::decode_string!($buf, Self::HINT.as_str(), $field)
    }};
}

/// Computes additional length required in order to decode a string from its length bytes.
#[macro_export]
macro_rules! string_expected_length {
    (in: $bytes:ident, offset: $from:expr, name: $name:expr, field: $field:expr) => {{
        || -> Result<usize, Error> {
            let to = $from + 4;
            $crate::ensure_size!(name: $name, in: $bytes, size: to);
            let length: usize = $crate::cast_length!(u32::from_be_bytes($bytes[$from..to].try_into().unwrap()), $name, $field)?;
            Ok(4 + length)
        }()
    }};
    (in: $bytes:ident, offset: $from:expr, field: $field:expr) => {{
        $crate::string_expected_length!(in: $bytes, offset: $from, name: Self::HINT.as_str(), field: $field)
    }};
}
