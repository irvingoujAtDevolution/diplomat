use ironvnc_core::{cast_length, check_size, Encoding, EncodingId, Error, PixelFormat, WriteCursor};

/// The zlib encoding uses [zlib] to compress rectangles according to the [Raw] Encoding.
///
/// A single zlib "stream" object is used for a given RFB connection, so that zlib rectangles must
/// be encoded and decoded strictly in order.
///
/// [zlib]: http://zlib.net
/// [Raw]: ../../ironvnc_rfc6143_pdu/encoding/struct.Raw.html
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Zlib;

impl Encoding for Zlib {
    const ID: EncodingId = EncodingId::ZLIB;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 4 /* length */;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "Zlib encoding", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        // TODO(@CBenoit): use `split_array_ref` when stabilized: https://github.com/rust-lang/rust/issues/90091
        // Alternatively, `split_first_chunk`: https://github.com/rust-lang/rust/pull/117561
        let tag: [u8; Self::TAG_LENGTH] = bytes[..Self::TAG_LENGTH].try_into().unwrap();

        // The tag only contains the length of the payload.
        let len: usize = cast_length!(u32::from_be_bytes(tag), "Zlib encoding", "length")?;

        Ok(Some(Self::TAG_LENGTH + len))
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExtendedClipboard;

impl Encoding for ExtendedClipboard {
    const ID: EncodingId = EncodingId::EXTENDED_CLIPBOARD;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        Ok(Some(0))
    }
}
