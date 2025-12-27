use ironvnc_core::{Encoding, EncodingId, Error, PixelFormat, WriteCursor, cast_length, check_size};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ZlibHalftone;

impl Encoding for ZlibHalftone {
    const ID: EncodingId = EncodingId::ZLIB_HALFTONE;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 4 /* payload length */;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "ZlibHalftone", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes
            .split_first_chunk::<{ Self::TAG_LENGTH }>()
            .expect("`bytes` is checked to have at least Self::TAG_LENGTH bytes");

        // The tag only contains the length of the payload
        let len: usize = cast_length!(u32::from_be_bytes(*tag), "ZlibHalftone", "length")?;
        let Some(data_length) = Self::TAG_LENGTH.checked_add(len) else {
            return Err(Error::FieldTooBig {
                name: "ZlibHalftoneEncoding",
                field: "data_length",
            });
        };

        Ok(Some(data_length))
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Zlib16Gray;

impl Encoding for Zlib16Gray {
    const ID: EncodingId = EncodingId::ZLIB_16GRAY;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 4 /* payload length */;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "Zlib16Gray", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes
            .split_first_chunk::<{ Self::TAG_LENGTH }>()
            .expect("`bytes` is checked to have at least Self::TAG_LENGTH bytes");

        // The tag only contains the length of the payload
        let len: usize = cast_length!(u32::from_be_bytes(*tag), "Zlib16Gray", "length")?;
        let Some(data_length) = Self::TAG_LENGTH.checked_add(len) else {
            return Err(Error::FieldTooBig {
                name: "Zlib16GrayEncoding",
                field: "data_length",
            });
        };

        Ok(Some(data_length))
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ZlibThousands;

impl Encoding for ZlibThousands {
    const ID: EncodingId = EncodingId::ZLIB_THOUSANDS;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 4 /* payload length */;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "ZlibThousands", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes
            .split_first_chunk::<{ Self::TAG_LENGTH }>()
            .expect("`bytes` is checked to have at least Self::TAG_LENGTH bytes");

        // The tag only contains the length of the payload
        let len: usize = cast_length!(u32::from_be_bytes(*tag), "ZlibThousands", "length")?;
        let Some(data_length) = Self::TAG_LENGTH.checked_add(len) else {
            return Err(Error::FieldTooBig {
                name: "ZlibThousands",
                field: "data_length",
            });
        };
        Ok(Some(data_length))
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArdMvs;

impl Encoding for ArdMvs {
    const ID: EncodingId = EncodingId::ARD_MVS;

    const IS_PSEUDO: bool = false;

    const TAG_LENGTH: usize = 4;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "ArdMvs", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes
            .split_first_chunk::<{ Self::TAG_LENGTH }>()
            .expect("`bytes` is checked to have at least Self::TAG_LENGTH bytes");

        // The tag only contains the length of the payload.
        let len: usize = cast_length!(u32::from_be_bytes(*tag), "ArdMvs", "length")?;
        let Some(data_length) = Self::TAG_LENGTH.checked_add(len) else {
            return Err(Error::FieldTooBig {
                name: "ArdMvsEncoding",
                field: "data_length",
            });
        };
        Ok(Some(data_length))
    }
}
