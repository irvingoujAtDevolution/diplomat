use ironvnc_core::AsAny;
use tokio::io::{AsyncRead, AsyncWrite};

mod codec;
mod framed;
mod ra2;

pub use self::codec::{TokioRa2Codec, TokioVncCodec};
pub use self::framed::{FilteredStream, LocalTokioFramed, LocalTokioStream, TokioFramed, TokioStream};
pub use self::ra2::TokioRa2Stream;

pub trait AsyncReadWrite: AsyncRead + AsyncWrite + Unpin + AsAny {}

impl<T> AsyncReadWrite for T where T: AsyncRead + AsyncWrite + Unpin + 'static {}

pub type ErasedReadWrite = Box<dyn AsyncReadWrite>;
