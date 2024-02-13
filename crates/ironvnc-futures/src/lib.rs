use futures_util::{AsyncRead, AsyncWrite};

mod codec;
mod framed;
mod ra2;

pub use codec::{FuturesRa2Codec, FuturesVncCodec};
pub use framed::{FuturesFramed, FuturesStream, LocalFuturesFramed, LocalFuturesStream};
pub use ra2::FuturesRa2Stream;

pub trait AsyncReadWrite: AsyncRead + AsyncWrite + Unpin {}

impl<T> AsyncReadWrite for T where T: AsyncRead + AsyncWrite + Unpin {}

pub type ErasedReadWrite = Box<dyn AsyncReadWrite>;
