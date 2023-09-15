use std::io;

use ironvnc_pdu::{Pdu, PduDecodeOwned, PduEncode};

/// VNC `Decoder` and `Encoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VncCodec<T>(core::marker::PhantomData<T>);

impl<T> VncCodec<T> {
    pub fn new() -> Self {
        Self(core::marker::PhantomData::<T>::default())
    }
}

#[cfg(feature = "tokio")]
mod __tokio_impl {
    use bytes::BytesMut;
    use tokio_util::codec::{Decoder, Encoder};

    use super::*;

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
}

#[cfg(feature = "futures")]
mod __futures_impl {
    use asynchronous_codec::{Decoder, Encoder};

    use super::*;

    impl<T> Decoder for VncCodec<T>
    where
        T: PduDecodeOwned + Pdu,
    {
        type Item = T;

        type Error = io::Error;

        fn decode(&mut self, src: &mut bytes::BytesMut) -> Result<Option<Self::Item>, Self::Error> {
            let item = ironvnc_pdu::decode_frame(src)?;
            Ok(item)
        }
    }

    impl<T: PduEncode> Encoder for VncCodec<T> {
        type Item = T;
        type Error = io::Error;

        fn encode(&mut self, item: T, mut dst: &mut bytes::BytesMut) -> Result<(), Self::Error> {
            ironvnc_pdu::encode_frame(&item, &mut dst)?;
            Ok(())
        }
    }
}
