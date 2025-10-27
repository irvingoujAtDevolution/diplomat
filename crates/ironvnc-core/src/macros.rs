//! Helper macros for PDU encoding and decoding
//!
//! Some are exported and available to external crates

/// Checks whether a is within tol to b
#[macro_export]
macro_rules! float_eq {
    ($a:expr, $b:expr, $tol:expr) => {{ ($a - $b).abs() < $tol }};
    ($a:expr, $b:expr) => {{ $crate::float_eq!($a, $b, 0.001) }};
}

/// Asserts whether a is within tol to b
#[macro_export]
macro_rules! assert_float_eq {
    ($a:expr, $b:expr, $tol:expr) => {
        assert!($crate::float_eq!($a, $b, $tol))
    };
    ($a:expr, $b:expr) => {
        assert!($crate::float_eq!($a, $b))
    };
}

/// Checks whether a received buffer has enough bytes.
#[macro_export]
macro_rules! check_size {
    (in: $buf:ident, size: $expected:expr) => {{
        let received = $buf.len();
        let expected = $expected;
        if !(received >= expected) {
            return Ok(Option::<usize>::None);
        }
    }};
}

/// Checks whether a received buffer has enough bytes for a fixed part of a packet.
#[macro_export]
macro_rules! check_fixed_part_size {
    (in: $buf:ident) => {{
        $crate::check_size!(in: $buf, size: Self::FIXED_PART_SIZE)
    }};
}

/// Checks whether a received buffer has enough bytes for a body's fixed part of a packet.
#[macro_export]
macro_rules! check_body_fixed_part_size {
    (in: $buf:ident) => {{
        $crate::check_size!(in: $buf, size: Self::BODY_FIXED_PART_SIZE)
    }};
}

/// Ensures that a given buffer has the expected size.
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
        $crate::ensure_size!(name: <Self as $crate::StaticName>::NAME, in: $buf, size: $expected)
    }};
}

/// Ensures that a given buffer has enough bytes for a fixed part of a packet.
#[macro_export]
macro_rules! ensure_fixed_part_size {
    (in: $buf:ident) => {{
        $crate::ensure_size!(name: <Self as $crate::StaticName>::NAME, in: $buf, size: Self::FIXED_PART_SIZE)
    }};
}

/// Ensures that a given buffer has enough bytes for a body's fixed part of a packet.
#[macro_export]
macro_rules! ensure_body_fixed_part_size {
    (in: $buf:ident) => {{
        $crate::ensure_size!(name: <Self as $crate::StaticName>::NAME, in: $buf, size: Self::BODY_FIXED_PART_SIZE)
    }};
}

/// Casts one numeric type into another. Returns [`Error::InvalidMessage`] if conversion is unsuccessful.
///
/// [`Error::InvalidMessage`]: crate::Error::InvalidMessage
#[macro_export]
macro_rules! cast_length {
    ($len:expr, $name:expr, $field:expr) => {{
        $len.try_into().map_err(|_| $crate::Error::InvalidMessage {
            name: $name,
            field: $field,
            reason: "too many elements",
        })
    }};
    ($len:expr, $field:expr) => {{ $crate::cast_length!($len, <Self as $crate::StaticName>::NAME, $field) }};
}

/// Casts one numeric type into integer. Returns [`Error::InvalidMessage`] if conversion is unsuccessful.
///
/// [`Error::InvalidMessage`]: crate::Error::InvalidMessage
#[macro_export]
macro_rules! cast_int {
    ($len:expr, $name:expr, $field:expr) => {{
        $len.try_into().map_err(|_| $crate::Error::InvalidMessage {
            name: $name,
            field: $field,
            reason: "out of range integral type conversion",
        })
    }};
    ($len:expr, $field:expr) => {{ $crate::cast_int!($len, <Self as $crate::StaticName>::NAME, $field) }};
}

/// Encodes a string length along its data. Useful helper when length and data are contiguous.
#[macro_export]
macro_rules! encode_string {
    ($buf:expr, $string:expr, $name:expr, $field:expr) => {{
        let length = $crate::cast_length!($string.len(), $name, $field)?;
        $buf.write_u32(length);
        $buf.write_slice($string.as_bytes());
    }};
    ($buf:expr, $string:expr, $field:expr) => {{ $crate::encode_string!($buf, $string, <Self as $crate::StaticName>::NAME, $field) }};
}

/// Decodes a string length along its data. Useful helper when length and data are contiguous.
#[macro_export]
macro_rules! decode_string {
    ($buf:ident, $name:expr, $field:expr) => {{
        $crate::ensure_size!(name: $name, in: $buf, size: 4);
        let length: usize = $crate::cast_length!($buf.read_u32(), $name, $field)?;
        $crate::ensure_size!(name: $name, in: $buf, size: length);
        VncStr::from_slice($buf.read_slice(length))
    }};
    ($buf:ident, $field:expr) => {{
        $crate::decode_string!($buf, <Self as $crate::StaticName>::NAME, $field)
    }};
}

/// Computes additional length required in order to decode a string from its length bytes.
#[macro_export]
macro_rules! string_check_length {
    (in: $bytes:ident, offset: $from:expr, name: $name:expr, field: $field:expr) => {{
        let to = $from + 4;
        $crate::check_size!(in: $bytes, size: to);
        let length: usize = $crate::cast_length!(u32::from_be_bytes($bytes[$from..to].try_into().unwrap()), $name, $field)?;
        length
    }};
    (in: $bytes:ident, offset: $from:expr, field: $field:expr) => {{
        $crate::string_check_length!(in: $bytes, offset: $from, name: <Self as $crate::StaticName>::NAME, field: $field)
    }};
}

/// Asserts that the traits support dynamic dispatch.
///
/// From <https://docs.rs/static_assertions/latest/src/static_assertions/assert_obj_safe.rs.html#72-76>
#[macro_export]
macro_rules! assert_obj_safe {
    ($($xs:path),+ $(,)?) => {
        $(const _: Option<&dyn $xs> = None;)+
    };
}

/// Asserts that the type implements _all_ of the given traits.
///
/// From <https://docs.rs/static_assertions/1.1.0/src/static_assertions/assert_impl.rs.html#113-121>
#[macro_export]
macro_rules! assert_impl {
    ($type:ty: $($trait:path),+ $(,)?) => {
        const _: fn() = || {
            // Only callable when `$type` implements all traits in `$($trait)+`.
            fn assert_impl_all<T: ?Sized $(+ $trait)+>() {}
            assert_impl_all::<$type>();
        };
    };
}

/// Implements additional traits for a plain old data structure (POD).
#[macro_export]
macro_rules! impl_pdu_pod {
    ($pdu_ty:ty) => {
        impl $crate::Pdu for $pdu_ty {}

        impl $crate::IntoOwned for $pdu_ty {
            type Owned = Self;

            fn into_owned(self) -> Self::Owned {
                self
            }
        }

        impl $crate::DecodeOwned for $pdu_ty {
            fn decode_owned_cursor(src: &mut $crate::ReadCursor<'_>) -> Result<Self, $crate::Error> {
                <Self as $crate::Decode>::decode_cursor(src)
            }
        }

        impl $crate::StaticName for $pdu_ty {
            const NAME: &'static str = stringify!($pdu_ty);
        }

        const _: fn() = || {
            fn assert_impl_all<'a, T: ?Sized + $crate::WellDefinedPdu<'a>>() {}
            assert_impl_all::<$pdu_ty>();
        };
    };
}

/// Implements additional traits for a borrowing PDU and defines a static-bounded owned version.
#[macro_export]
macro_rules! impl_pdu_borrowing {
    ($pdu_ty:ident, $owned_ty:ident) => {
        impl $crate::Pdu for $pdu_ty<'_> {}

        pub type $owned_ty = $pdu_ty<'static>;

        impl $crate::DecodeOwned for $owned_ty {
            fn decode_owned_cursor(src: &mut $crate::ReadCursor<'_>) -> Result<Self, $crate::Error> {
                let pdu = <$pdu_ty as $crate::Decode>::decode_cursor(src)?;
                Ok($crate::IntoOwned::into_owned(pdu))
            }
        }

        impl $crate::StaticName for $pdu_ty<'_> {
            const NAME: &'static str = stringify!($pdu_ty);
        }

        const _: fn() = || {
            fn assert_impl_all<'a, T: ?Sized + $crate::WellDefinedPdu<'a>>() {}
            assert_impl_all::<$pdu_ty>();
        };
    };
}

/// Implements [`Encoding`] trait for simple pseudo-encoding.
///
/// [`Encoding`]: crate::encoding::Encoding
#[macro_export]
macro_rules! impl_simple_pseudo_encoding {
    ($name:ident, $id:expr) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name;

        impl $crate::Encoding for $name {
            const ID: EncodingId = $id;
            const IS_PSEUDO: bool = false;
            const TAG_LENGTH: usize = 0;

            fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
                dst.write_slice(data);
                Ok(())
            }

            fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
                Ok(Some(0))
            }
        }
    };
}

/// Defines a strongly typed data structure composing multiple encodings together.
///
/// This must be distinguished from [`EncodingId`](crate::encoding::EncodingId), which is very lenient,
/// accepting any value. The enum defined using this macro is useful when specifying the set of
/// actually supported encoding types, that we are ready to accept inside frame update messages.
#[macro_export]
macro_rules! define_encoding_set {
    (
        $(#[$outer:meta])*
        $vis:vis struct $set_name:ident => enum $enum_name:ident {
            $( $encoding:ident, )*
        }
    ) => {
        $(#[$outer])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $vis struct $set_name;

        impl $crate::EncodingSet for $set_name {
            fn values(&self) -> &[$crate::EncodingId] {
                &[
                    $( <$encoding as $crate::Encoding>::ID, )*
                ]
            }

            fn find_data_length(
                &self,
                id: $crate::EncodingId,
                src: &[u8],
                pixel_format: &$crate::PixelFormat,
                rect_width: u16,
                rect_height: u16
            ) -> Result<Option<usize>, $crate::Error> {
                match id {
                    $( <$encoding as $crate::Encoding>::ID => <$encoding as $crate::Encoding>::find_data_length(src, pixel_format, rect_width, rect_height), )*
                    _ => Err($crate::Error::Other {
                        context: $crate::ErrorContext::new("unknown encoding type"),
                    }),
                }
            }

            fn unpack_payload<'de>(
                &self,
                id: $crate::EncodingId,
                src: &'de [u8],
                pixel_format: &$crate::PixelFormat,
                rect_width: u16,
                rect_height: u16,
            ) -> Result<&'de [u8], $crate::Error> {
                match id {
                    $( <$encoding as $crate::Encoding>::ID => <$encoding as $crate::Encoding>::unpack_payload(src, pixel_format, rect_width, rect_height), )*
                    _ => Err($crate::Error::Other {
                        context: $crate::ErrorContext::new("unknown encoding type"),
                    }),
                }
            }

            fn tag_length(&self, id: $crate::EncodingId) -> Result<usize, $crate::Error> {
                match id {
                    $( <$encoding as $crate::Encoding>::ID => Ok(<$encoding as $crate::Encoding>::TAG_LENGTH), )*
                    _ => Err($crate::Error::Other {
                        context: $crate::ErrorContext::new("unknown encoding type"),
                    }),
                }
            }
        }

        #[doc = "Strongly typed enumeration for encodings belonging to the set defined by [`"]
        #[doc = stringify!($set_name)]
        #[doc = "`]"]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $vis enum $enum_name {
            $( $encoding, )*
        }

        impl TryFrom<$crate::EncodingId> for $enum_name {
            type Error = $crate::Error;

            fn try_from(value: $crate::EncodingId) -> Result<Self, Self::Error> {
                $(
                    if <$encoding as $crate::Encoding>::ID == value {
                        return Ok(Self::$encoding);
                    }
                )*

                Err($crate::Error::Other {
                    context: $crate::ErrorContext::new("unsupported encoding type"),
                })
            }
        }

        impl From<$enum_name> for $crate::EncodingId {
            fn from(value: $enum_name) -> Self {
                $crate::EncodingType::encoding_id(&value)
            }
        }

        impl $crate::EncodingType for $enum_name {
            fn from_encoding_id(id: $crate::EncodingId) -> Result<Self, $crate::Error> {
                <Self as TryFrom<$crate::EncodingId>>::try_from(id)
            }

            fn is_pseudo(&self) -> bool {
                match self {
                    $( Self::$encoding => <$encoding as $crate::Encoding>::IS_PSEUDO, )*
                }
            }

            fn write_data(&self, dst: &mut $crate::WriteCursor<'_>, data: &[u8]) -> Result<(), $crate::Error> {
                match self {
                    $( Self::$encoding => <$encoding as $crate::Encoding>::write_data(dst, data), )*
                }
            }

            fn find_data_length(
                &self,
                src: &[u8],
                pixel_format: &$crate::PixelFormat,
                rect_width: u16,
                rect_height: u16
            ) -> Result<Option<usize>, $crate::Error> {
                match self {
                    $( Self::$encoding => <$encoding as $crate::Encoding>::find_data_length(src, pixel_format, rect_width, rect_height), )*
                }
            }

            fn tag_length(&self) -> usize {
                match self {
                    $( Self::$encoding => <$encoding as $crate::Encoding>::TAG_LENGTH, )*
                }
            }

            fn encoding_id(&self) -> $crate::EncodingId {
                match self {
                    $( Self::$encoding => <$encoding as $crate::Encoding>::ID, )*
                }
            }

            fn unpack_payload<'de>(
                &self,
                src: &'de [u8],
                pixel_format: &$crate::PixelFormat,
                rect_width: u16,
                rect_height: u16
            ) -> Result<&'de [u8], $crate::Error> {
                match self {
                    $( Self::$encoding => <$encoding as $crate::Encoding>::unpack_payload(src, pixel_format, rect_width, rect_height), )*
                }
            }
        }
    }
}
