use std::io;

use asynchronous_codec::{Decoder, Encoder};
use bytes::BytesMut;
use ironvnc_async::codec::{Ra2Codec, VncCodec};
use ironvnc_core::{FindLength, Pdu, PduDecodeOwned, PduEncode};

#[derive(Debug, Clone, Copy, Default)]
pub struct FuturesVncCodec<T>(VncCodec<T>);

impl<T> FuturesVncCodec<T> {
    pub fn new() -> Self {
        Self(VncCodec::new())
    }
}

impl<T> Decoder for FuturesVncCodec<T>
where
    T: PduDecodeOwned + Pdu + FindLength,
{
    type Item = T;

    type Error = io::Error;

    fn decode(&mut self, src: &mut bytes::BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        Ok(self.0.decode(src)?)
    }
}

impl<T: PduEncode> Encoder for FuturesVncCodec<T> {
    type Item<'a> = T;
    type Error = io::Error;

    fn encode(&mut self, item: T, dst: &mut bytes::BytesMut) -> Result<(), Self::Error> {
        Ok(self.0.encode(item, dst)?)
    }
}

pub struct FuturesRa2Codec(Ra2Codec);

impl FuturesRa2Codec {
    pub fn new(codec: Ra2Codec) -> Self {
        Self(codec)
    }
}

impl Decoder for FuturesRa2Codec {
    type Item = Vec<u8>;
    type Error = io::Error;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        Ok(self.0.decode(src)?)
    }
}

impl Encoder for FuturesRa2Codec {
    type Item<'a> = Vec<u8>;
    type Error = io::Error;

    fn encode(&mut self, item: Self::Item<'_>, dst: &mut BytesMut) -> Result<(), Self::Error> {
        Ok(self.0.encode(item, dst)?)
    }
}
