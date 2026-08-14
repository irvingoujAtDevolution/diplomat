use futures_util::{AsyncRead, AsyncWrite};

mod codec;
mod encrypted;
mod framed;

pub use codec::{FuturesRa2Codec, FuturesVncCodec};
pub use encrypted::FuturesEncryptedStream;
pub use framed::{FuturesFramed, FuturesStream, LocalFuturesFramed, LocalFuturesStream};

pub trait AsyncReadWrite: AsyncRead + AsyncWrite + Unpin {}

impl<T> AsyncReadWrite for T where T: AsyncRead + AsyncWrite + Unpin {}

pub type ErasedReadWrite = Box<dyn AsyncReadWrite>;
