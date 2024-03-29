use ironvnc_core::{
    cast_int, ensure_size, impl_pdu_pod, Decode, Encode, Error, FindLength, Hint, ReadCursor, StaticHint, WriteCursor,
};

use crate::file_transfer::sub_header::UltraFileTransferSubHeader;
use crate::file_transfer::{ContentParam, UltraFileTransferVersion};

#[derive(Debug)]
struct AbortHint;

impl Hint for AbortHint {
    fn as_str(&self) -> &'static str {
        "Abort"
    }
}

/// It's a session abort if there's ongoing file transfer.
///
/// Otherwise, It's sent by an ancient server(<= 18) in response to permission request.
/// The permission value has the following meaning:
/// * u32::MAX - File transfer is not allowed.
/// * Other - File transfer is available.
///
/// See: [UltraVNC source code][source].
///
/// The version is set to  the file transfer version when sent from client and equal to 0 when sent from the server.
///
/// [source]: https://github.com/ultravnc/UltraVNC/blob/29de68dbb015c5c1607125da785c8fd4218dd7ce/vncviewer/FileTransfer.cpp#L602-L620
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Abort {
    pub permission: u32,
    pub version: UltraFileTransferVersion,
}

impl StaticHint for Abort {
    const HINT: &'static dyn Hint = &AbortHint;
}

impl_pdu_pod!(Abort);

impl FindLength for Abort {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        UltraFileTransferSubHeader::find_frame_length(bytes)
    }
}

impl<'de> Decode<'de> for Abort {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader {
            content_param,
            length,
            size,
        } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);
        let _data = src.read_slice(length);

        Ok(Abort {
            permission: size,
            version: UltraFileTransferVersion(cast_int!(content_param.0, "version")?),
        })
    }
}

impl Encode for Abort {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        UltraFileTransferSubHeader {
            content_param: ContentParam(u16::from(self.version.0)),
            size: self.permission,
            length: 0,
        }
        .encode_cursor(dst)?;

        Ok(())
    }

    fn frame_length(&self) -> usize {
        UltraFileTransferSubHeader::FIXED_PART_SIZE
    }
}
