use bytes::BytesMut;
use ironrealvnc_pdu::rsa_aes::{OwnedRsaAesMessage, RsaAesMessage};
use ironvnc_connector::security_handshake::Ra2Context;
use ironvnc_core::{FindLength, Pdu, PduDecodeOwned, PduEncode};

/// VNC `Decoder` and `Encoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VncCodec<T>(core::marker::PhantomData<T>);

impl<T> VncCodec<T> {
    pub fn new() -> Self {
        Self(core::marker::PhantomData::<T>)
    }
}

impl<T> VncCodec<T>
where
    T: PduDecodeOwned + FindLength + Pdu,
{
    pub fn decode(&mut self, src: &mut BytesMut) -> Result<Option<T>, ironvnc_core::Error> {
        let frame = ironvnc_core::decode_frame(src, |src| T::find_frame_length(src))?;

        let Some(frame) = frame else {
            return Ok(None);
        };

        // Parse the VNC message contained in this frame
        let mut cursor = ironvnc_core::ReadCursor::new(&frame);
        let message = T::decode_owned_cursor(&mut cursor)?;
        debug_assert_eq!(cursor.len(), 0);

        Ok(Some(message))
    }
}

impl<T> VncCodec<T>
where
    T: PduEncode,
{
    pub fn encode(&mut self, item: T, dst: &mut bytes::BytesMut) -> Result<(), ironvnc_core::Error> {
        ironvnc_core::encode_frame(&item, dst)?;
        Ok(())
    }
}

pub struct Ra2Codec {
    ra2_context: Ra2Context,
    vnc_codec: VncCodec<OwnedRsaAesMessage>,
}

impl Ra2Codec {
    pub fn new(ra2_context: Ra2Context) -> Self {
        Self {
            ra2_context,
            vnc_codec: VncCodec::new(),
        }
    }

    pub fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Vec<u8>>, ironvnc_core::Error> {
        let message = match self.vnc_codec.decode(src)? {
            Some(message) => message,
            None => return Ok(None),
        };

        let decrypted = self.ra2_context.decrypt(message)?;

        Ok(Some(decrypted))
    }

    pub fn encode(&mut self, item: Vec<u8>, dst: &mut BytesMut) -> Result<(), ironvnc_core::Error> {
        let encrypted_message = self.ra2_context.encrypt(&item)?;

        self.vnc_codec.encode(
            RsaAesMessage {
                encrypted_message: encrypted_message.into(),
            },
            dst,
        )
    }
}
