mod zlib;

pub use self::zlib::*;

mod hextile;

pub use self::hextile::*;

mod tight;

pub use self::tight::*;

mod rre;

pub use self::rre::*;

// TODO: CoRRE and RRE could share a single implementation using generics.
// CoRRE and RRE encodings are identical except that CoRRE uses u8 for subrectangle geometry, while RRE uses u16.
mod corre;

pub use self::corre::*;

mod zrle;

pub use self::zrle::*;
