use alloc::borrow::Cow;
use alloc::vec::Vec;

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, WriteCursor,
    ensure_size, impl_pdu_borrowing,
};

use super::ContentParam;
use crate::file_transfer::sub_header::UltraFileTransferSubHeader;

const CHECKSUM_SIZE: usize = 4;

#[derive(Debug)]
struct FileChecksumsHint;

impl Hint for FileChecksumsHint {
    fn as_str(&self) -> &'static str {
        "FileChecksums"
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FileChecksums<'a>(pub Cow<'a, [u32]>);

impl StaticHint for FileChecksums<'_> {
    const HINT: &'static dyn Hint = &FileChecksumsHint;
}

impl FindLength for FileChecksums<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let Some(length) = UltraFileTransferSubHeader::find_frame_length(bytes)? else {
            return Ok(None);
        };

        Ok(Some(length))
    }
}

impl_pdu_borrowing!(FileChecksums, OwnedFileChecksums);

impl<'a, 'de: 'a> Decode<'de> for FileChecksums<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader { length, .. } = UltraFileTransferSubHeader::decode_cursor(src)?;
        if length % CHECKSUM_SIZE != 0 {
            return Err(Error::InvalidMessage {
                name: FileChecksums::NAME,
                field: "checksums",
                reason: "server sent non-integral amount of checksums",
            });
        }

        ensure_size!(in: src, size: length);
        let bytes = src.read_slice(length);

        let checksums = if !bytes.is_empty() {
            // bytemuck::try_cast_slice can fail if bytes's address are not aligned to u32.
            if let Ok(checksums) = bytemuck::try_cast_slice(bytes) {
                Cow::Borrowed(checksums)
            } else {
                let mut checksums = Vec::with_capacity(bytes.len() / CHECKSUM_SIZE);
                bytes
                    .chunks_exact(CHECKSUM_SIZE)
                    .map(TryFrom::<&[u8]>::try_from)
                    // It's safe to unwrap here since the length is validated before.
                    .map(Result::unwrap)
                    .map(u32::from_le_bytes)
                    .for_each(|checksum| {
                        checksums.push(checksum);
                    });

                Cow::Owned(checksums)
            }
        } else {
            #[expect(
                clippy::as_conversions,
                reason = "`as` used here to help the compiler to infer target type"
            )]
            Cow::Borrowed(&[] as &[u32])
        };

        Ok(Self(checksums))
    }
}

impl Encode for FileChecksums<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let length = self.0.len().checked_mul(CHECKSUM_SIZE).ok_or(Error::FieldTooBig {
            name: Self::NAME,
            field: "checksums_length",
        })?;

        UltraFileTransferSubHeader {
            content_param: ContentParam(0),
            size: 0,
            length,
        }
        .encode_cursor(dst)?;

        if !self.0.is_empty() {
            if let Ok(slice) = bytemuck::try_cast_slice(self.0.as_ref()) {
                dst.write_slice(slice);
            } else {
                self.0.iter().copied().map(u32::to_le_bytes).for_each(|checksum| {
                    dst.write_slice(&checksum);
                });
            }
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let checksums_length = self.0.len().saturating_mul(CHECKSUM_SIZE);
        let frame_length = UltraFileTransferSubHeader::FIXED_PART_SIZE.saturating_add(checksums_length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for FileChecksums<'_> {
    type Owned = FileChecksums<'static>;

    fn into_owned(self) -> Self::Owned {
        FileChecksums(Cow::Owned(self.0.into_owned()))
    }
}
