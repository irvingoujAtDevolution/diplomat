mod codec;
mod framed;
mod ra2;

pub use codec::{TokioRa2Codec, TokioVncCodec};
pub use framed::{LocalTokioFramed, LocalTokioStream, TokioFramed, TokioStream};
pub use ra2::TokioRa2Stream;
use tokio::io::{AsyncRead, AsyncWrite};

pub trait AsyncReadWrite: AsyncRead + AsyncWrite + Unpin {}

impl<T> AsyncReadWrite for T where T: AsyncRead + AsyncWrite + Unpin {}

pub type ErasedReadWrite = Box<dyn AsyncReadWrite>;
