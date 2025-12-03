use core::fmt::Debug;

use ironvnc_core::{
    Decode, Encode, Error, ErrorContext, FindLength, IntoOwned, Padding, ReadCursor, VncStr, WriteCursor, cast_length,
    ensure_size,
};

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Rfc6143Clipboard<'a> {
    pub text: VncStr<'a>,
}

pub type OwnedClipboardRfc6143 = Rfc6143Clipboard<'static>;

impl FindLength for Rfc6143Clipboard<'_> {
    const FIXED_PART_SIZE: usize = 3 /* padding */ + 4 /* length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_size!(name: "VncClipboardBody", in: src, size: Self::FIXED_PART_SIZE);

        Padding::<3>::read(&mut src);

        let length = src.read_i32().checked_abs().ok_or_else(|| Error::Other {
            context: ErrorContext::new("abs on clipboard length exceed valid range of values"),
        })?;

        let length: usize = cast_length!(length, "VncClipboardBody", "body length")?;
        let Some(frame_length) = Self::FIXED_PART_SIZE.checked_add(length) else {
            return Err(Error::FieldTooBig {
                name: "VncClipboardBody",
                field: "frame_length",
            });
        };

        Ok(Some(frame_length))
    }
}

impl Encode for Rfc6143Clipboard<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "VncClipboardBody", in: dst, size: self.frame_length());

        Padding::<3>::write(dst);

        let length: i32 = cast_length!(self.text.as_bytes().len(), "VncClipboardBody", "text")?;
        dst.write_i32(length);
        dst.write_slice(self.text.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(self.text.as_bytes().len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'a, 'de: 'a> Decode<'de> for Rfc6143Clipboard<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_size!(name: "VncClipboardBody", in: src, size: Self::FIXED_PART_SIZE);

        Padding::<3>::read(src);

        let length = src.read_i32();

        let length_usize = length.checked_abs().ok_or_else(|| Error::Other {
            context: ErrorContext::new("abs on clipboard length exceed valid range of values"),
        })?;
        let length_usize: usize = cast_length!(length_usize, "VncClipboardBody", "body length")?;
        ensure_size!(name: "VncClipboardBody body", in: src, size: length_usize);

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id123
        // The format of these messages are altered so that length is now signed rather than unsigned.
        // A positive value of length indicates that the message follows the original format with 8859-1 text data
        // A negative value of length indicates that the extended message format is used and
        // abs(length) is the total number of following bytes.
        if length >= 0 {
            let text = src.read_slice(length_usize);
            Ok(Self {
                text: VncStr::from_slice(text),
            })
        } else {
            // rfc6143 doesn't support extended clipboard
            Err(Error::Other {
                context: ErrorContext::new("rfc6143 doesn't support extended clipboard"),
            })
        }
    }
}

impl IntoOwned for Rfc6143Clipboard<'_> {
    type Owned = OwnedClipboardRfc6143;

    fn into_owned(self) -> Self::Owned {
        OwnedClipboardRfc6143 {
            text: self.text.into_owned(),
        }
    }
}
