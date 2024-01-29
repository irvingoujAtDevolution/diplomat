use std::io;

use ironvnc_core::{Pdu, PduDecodeOwned, PduEncode};

/// VNC `Decoder` and `Encoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VncCodec<T>(core::marker::PhantomData<T>);

impl<T> VncCodec<T> {
    pub fn new() -> Self {
        Self(core::marker::PhantomData::<T>)
    }
}

#[cfg(feature = "tokio")]
mod __tokio_impl {
    use bytes::BytesMut;
    use ironvnc_core::FindLength;
    use tokio_util::codec::{Decoder, Encoder};

    use super::*;

    impl<T> Decoder for VncCodec<T>
    where
        T: PduDecodeOwned + FindLength + Pdu,
    {
        type Item = T;

        type Error = io::Error;

        fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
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

    impl<T: PduEncode> Encoder<T> for VncCodec<T> {
        type Error = io::Error;

        fn encode(&mut self, item: T, dst: &mut BytesMut) -> Result<(), Self::Error> {
            ironvnc_core::encode_frame(&item, dst)?;
            Ok(())
        }
    }
}

#[cfg(feature = "futures")]
mod __futures_impl {
    use asynchronous_codec::{Decoder, Encoder};
    use ironvnc_core::FindLength;

    use super::*;

    impl<T> Decoder for VncCodec<T>
    where
        T: PduDecodeOwned + Pdu + FindLength,
    {
        type Item = T;

        type Error = io::Error;

        fn decode(&mut self, src: &mut bytes::BytesMut) -> Result<Option<Self::Item>, Self::Error> {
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

    impl<T: PduEncode> Encoder for VncCodec<T> {
        type Item<'a> = T;
        type Error = io::Error;

        fn encode(&mut self, item: T, dst: &mut bytes::BytesMut) -> Result<(), Self::Error> {
            ironvnc_core::encode_frame(&item, dst)?;
            Ok(())
        }
    }
}
