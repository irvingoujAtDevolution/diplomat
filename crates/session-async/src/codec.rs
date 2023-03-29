use std::io;

use bytes::BytesMut;
use ironvnc_pdu::{Pdu, PduDecodeOwned, PduEncode};
use tokio_util::codec::{Decoder, Encoder};

/// VNC `Decoder` and `Encoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VncCodec<T>(core::marker::PhantomData<T>);

impl<T> Decoder for VncCodec<T>
where
    T: PduDecodeOwned + Pdu,
{
    type Item = T;

    type Error = io::Error;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        let item = ironvnc_pdu::decode_frame(src)?;
        Ok(item)
    }
}

impl<T: PduEncode> Encoder<T> for VncCodec<T> {
    type Error = io::Error;

    fn encode(&mut self, item: T, dst: &mut BytesMut) -> Result<(), Self::Error> {
        ironvnc_pdu::encode_frame(&item, dst)?;
        Ok(())
    }
}
