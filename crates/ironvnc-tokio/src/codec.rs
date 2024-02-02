use std::io;

use bytes::BytesMut;
use ironvnc_async::codec::{Ra2Codec, VncCodec};
use ironvnc_core::{FindLength, Pdu, PduDecodeOwned, PduEncode};
use tokio_util::codec::{Decoder, Encoder};

#[derive(Debug, Clone, Copy, Default)]
pub struct TokioVncCodec<T>(VncCodec<T>);

impl<T> TokioVncCodec<T> {
    pub fn new() -> Self {
        Self(VncCodec::new())
    }
}

impl<T> Decoder for TokioVncCodec<T>
where
    T: PduDecodeOwned + FindLength + Pdu,
{
    type Item = T;

    type Error = io::Error;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        Ok(self.0.decode(src)?)
    }
}

impl<T: PduEncode> Encoder<T> for TokioVncCodec<T> {
    type Error = io::Error;

    fn encode(&mut self, item: T, dst: &mut BytesMut) -> Result<(), Self::Error> {
        Ok(self.0.encode(item, dst)?)
    }
}

pub struct TokioRa2Codec(Ra2Codec);

impl TokioRa2Codec {
    pub fn new(codec: Ra2Codec) -> Self {
        Self(codec)
    }
}

impl Decoder for TokioRa2Codec {
    type Item = Vec<u8>;
    type Error = io::Error;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        Ok(self.0.decode(src)?)
    }
}

impl Encoder<Vec<u8>> for TokioRa2Codec {
    type Error = io::Error;

    fn encode(&mut self, item: Vec<u8>, dst: &mut BytesMut) -> Result<(), Self::Error> {
        Ok(self.0.encode(item, dst)?)
    }
}
