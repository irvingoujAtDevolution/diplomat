use std::io;

use bytes::BytesMut;
use ironvnc_proto::Message;
use tokio_util::codec::{Decoder, Encoder};

/// VNC `Decoder` and `Encoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VncCodec<M: Message>(core::marker::PhantomData<M>);

impl<M: Message> Decoder for VncCodec<M> {
    type Item = M;

    type Error = io::Error;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        let item = ironvnc_proto::decode_frame::<M>(src)?;
        Ok(item)
    }
}

impl<M: Message> Encoder<M> for VncCodec<M> {
    type Error = io::Error;

    fn encode(&mut self, item: M, dst: &mut BytesMut) -> Result<(), Self::Error> {
        ironvnc_proto::encode_frame(item, dst)?;
        Ok(())
    }
}
