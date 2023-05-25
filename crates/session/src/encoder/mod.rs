mod raw;
mod zlib;

use alloc::vec::Vec;

pub use raw::RawEncoder;
pub use zlib::ZlibEncoder;

use crate::Error;

/// Encoding encoder trait
pub trait PixelsEncoder: Send + Sync {
    /// Different encodings encode different information in the result byte vector.
    /// The `Data` associated type specifies what data it needs to encode.
    type Data<'d>;

    /// Takes the input data and encodes it in the result byte vector.
    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error>;
}
