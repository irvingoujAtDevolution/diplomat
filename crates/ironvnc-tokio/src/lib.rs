use core::any::Any;

use tokio::io::{AsyncRead, AsyncWrite};

mod codec;
mod encrypted;
mod framed;

pub use self::codec::{TokioRa2Codec, TokioVncCodec};
pub use self::encrypted::TokioEncryptedStream;
pub use self::framed::{FilteredStream, LocalTokioFramed, LocalTokioStream, TokioFramed, TokioStream};

pub trait AsyncReadWrite: AsyncRead + AsyncWrite + Unpin + Any {}

impl<T> AsyncReadWrite for T where T: AsyncRead + AsyncWrite + Unpin + 'static {}

pub type ErasedReadWrite = Box<dyn AsyncReadWrite>;
