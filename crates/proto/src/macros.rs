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
}

macro_rules! ensure_fixed_part_size {
    (in: $buf:ident) => {{
        ensure_size!(name: Self::NAME, in: $buf, size: Self::FIXED_PART_SIZE)
    }};
}

macro_rules! cast_length {
    ($len:expr, $name:expr, $field:expr) => {{
        $len.try_into().map_err(|_| $crate::Error::InvalidMessage {
            name: $name,
            field: $field,
            reason: "too many elements",
        })
    }};
    ($len:expr, $field:expr) => {{
        cast_length!($len, Self::NAME, $field)
    }};
}

/// Encodes a string length along its data. Useful helper when length and data are contiguous.
macro_rules! encode_string {
    ($buf:expr, $string:expr, $name:expr, $field:expr) => {{
        use bytes::BufMut as _;

        || -> Result<(), Error> {
            let length = cast_length!($string.len(), $name, $field)?;
            $buf.put_u32(length);
            $buf.put($string.as_bytes());
            Ok(())
        }()
    }};
    ($buf:expr, $string:expr, $field:expr) => {{
        encode_string!($buf, $string, Self::NAME, $field)
    }};
}

/// Decodes a string length along its data. Useful helper when length and data are contiguous.
macro_rules! decode_string {
    ($buf:ident, $name:expr, $field:expr) => {{
        use bytes::{Buf as _, Bytes};

        || -> Result<Bytes, Error> {
            ensure_size!(name: $name, in: $buf, size: 4);
            let length: usize = cast_length!($buf.get_u32(), $name, $field)?;
            ensure_size!(name: $name, in: $buf, size: length);
            Ok($buf.split_to(length))
        }().map(Into::into)
    }};
    ($buf:ident, $field:expr) => {{
        decode_string!($buf, Self::NAME, $field)
    }};
}

/// Computes additional length required in order to decode a string from its length bytes.
macro_rules! string_expected_length {
    (in: $bytes:ident, offset: $from:expr, name: $name:expr, field: $field:expr) => {{
        || -> Result<usize, Error> {
            let to = $from + 4;
            ensure_size!(name: $name, in: $bytes, size: to);
            let length: usize = cast_length!(u32::from_be_bytes($bytes[$from..to].try_into().unwrap()), $name, $field)?;
            Ok(4 + length)
        }()
    }};
    (in: $bytes:ident, offset: $from:expr, field: $field:expr) => {{
        string_expected_length!(in: $bytes, offset: $from, name: Self::NAME, field: $field)
    }};
}
