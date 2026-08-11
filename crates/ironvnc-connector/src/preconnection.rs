use alloc::string::String;

use ironvnc_core::WriteBuf;

use crate::{ConnectorError, ConnectorErrorExt as _, ConnectorResult};

/// RDP preconnection PDU version 2 carried before the RFB protocol version exchange.
///
/// This wire format is used by VNC gateways that route a connection using the same PCB framing as
/// FreeRDP. The UTF-16 payload is opaque to the protocol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreconnectionBlob {
    /// Identifier used by the receiving gateway to select a connection target.
    pub id: u32,
    /// Opaque UTF-8 payload encoded as a null-terminated UTF-16LE string on the wire.
    pub payload: String,
}

impl PreconnectionBlob {
    const VERSION: u32 = 2;
    const FIXED_PART_SIZE: usize = 18;

    pub fn new(id: u32, payload: String) -> Self {
        Self { id, payload }
    }

    /// Writes a version 2 preconnection PDU and returns its encoded length.
    ///
    /// The format matches FreeRDP's `freerdp_client_send_pcb` behavior: flags are zero and the
    /// payload includes a UTF-16 null terminator.
    pub fn write_to(&self, output: &mut WriteBuf) -> ConnectorResult<usize> {
        if self.payload.contains('\0') {
            return Err(ConnectorError::general(
                "preconnection blob must not contain embedded null characters",
            ));
        }

        let utf16_len = self
            .payload
            .encode_utf16()
            .count()
            .checked_add(1)
            .ok_or_else(|| ConnectorError::general("preconnection blob length overflow"))?;
        let character_count = u16::try_from(utf16_len)
            .map_err(|_| ConnectorError::general("preconnection blob exceeds 65534 UTF-16 code units"))?;
        let size = Self::FIXED_PART_SIZE + usize::from(character_count) * 2;
        let size_u32 = u32::try_from(size).map_err(|_| ConnectorError::general("preconnection PDU size overflow"))?;

        output.write_u32(size_u32);
        output.write_u32(0);
        output.write_u32(Self::VERSION);
        output.write_u32(self.id);
        output.write_u16(character_count);
        self.payload.encode_utf16().for_each(|unit| output.write_u16(unit));
        output.write_u16(0);

        Ok(size)
    }
}

#[cfg(test)]
mod tests {
    use alloc::borrow::ToOwned as _;
    use alloc::string::{String, ToString as _};

    use ironvnc_core::WriteBuf;

    use super::PreconnectionBlob;

    #[test]
    fn writes_v2_pdu_with_null_terminated_utf16le_payload() {
        let blob = PreconnectionBlob::new(0x7856_3412, "A\u{1f600}".to_owned());
        let mut output = WriteBuf::new();

        assert_eq!(blob.write_to(&mut output).unwrap(), 26);
        assert_eq!(
            output.filled(),
            &[
                0x1a, 0x00, 0x00, 0x00, // cbSize
                0x00, 0x00, 0x00, 0x00, // flags
                0x02, 0x00, 0x00, 0x00, // version
                0x12, 0x34, 0x56, 0x78, // id
                0x04, 0x00, // cchPCB, including the null terminator
                0x41, 0x00, // A
                0x3d, 0xd8, 0x00, 0xde, // 😀
                0x00, 0x00, // null terminator
            ]
        );
    }

    #[test]
    fn writes_a_v2_header_for_an_empty_blob() {
        let blob = PreconnectionBlob::new(7, String::new());
        let mut output = WriteBuf::new();

        assert_eq!(blob.write_to(&mut output).unwrap(), 20);
        assert_eq!(
            output.filled(),
            &[
                0x14, 0x00, 0x00, 0x00, // cbSize
                0x00, 0x00, 0x00, 0x00, // flags
                0x02, 0x00, 0x00, 0x00, // version
                0x07, 0x00, 0x00, 0x00, // id
                0x01, 0x00, // cchPCB, including the null terminator
                0x00, 0x00, // null terminator
            ]
        );
    }

    #[test]
    fn rejects_an_embedded_null_character() {
        let blob = PreconnectionBlob::new(0, "first\0second".to_owned());
        let mut output = WriteBuf::new();

        let error = blob.write_to(&mut output).unwrap_err();
        assert_eq!(
            error.to_string(),
            "preconnection blob must not contain embedded null characters"
        );
        assert!(output.filled().is_empty());
    }
}
