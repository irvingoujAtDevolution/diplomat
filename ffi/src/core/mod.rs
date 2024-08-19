pub mod security;
pub mod string;
pub mod write_buf;

#[diplomat::bridge]
pub mod ffi {
    use crate::borrow;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    use crate::session::ffi::{ReadyToProcess, Session};
    use crate::utils::ffi::Bytes;

    #[diplomat::opaque]
    pub struct Core;

    impl Core {
        pub fn new() -> Box<Core> {
            Box::new(Core)
        }

        pub fn decode_frame(
            &self,
            input: &mut [u8],
            session: &Session,
            ready_to_process: &ReadyToProcess,
        ) -> Result<Option<Box<Bytes>>, Box<IronVncError>> {
            let ready_to_process = borrow!(ready_to_process);

            let mut byte_mut = bytes::BytesMut::with_capacity(input.len());
            byte_mut.copy_from_slice(input);

            let find_frame_length_fn = |src: &[u8]| session.0.find_frame_length(src, ready_to_process);

            let frame = ironvnc::core::decode_frame(&mut byte_mut, find_frame_length_fn)?;
            Ok(frame.map(|frame| Box::new(Bytes(frame))))
        }
    }
}
