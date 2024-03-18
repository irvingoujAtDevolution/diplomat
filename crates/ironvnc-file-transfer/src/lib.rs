#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

use core::fmt::Debug;

use anyhow::anyhow;
use ironvnc_core::Error;

pub type FileTransferStorage = Box<dyn Storage + Send + Sync + 'static>;

/// Allows clients to create their own [`Storage`] factories.
pub trait StorageFactory: Debug {
    /// Returns a new boxed [`Storage`] that will store a file at `path`.
    fn open_storage(&self, path: &str) -> Result<FileTransferStorage, Error>;
}

/// File storage interface.
pub trait Storage: StorageRead + StorageWrite + StorageSeek + StorageRename + Debug {
    /// Writes a chunk of size `src.len()` to the underlying buffer.
    fn write_chunk(&mut self, src: &[u8]) -> anyhow::Result<()> {
        self.write_all(src)
    }

    /// Reads a chunk of size `dst.len()` into `dst`.
    ///
    /// The caller is responsible for providing a buffer of the correct length.
    /// The length can be found by choosing the min value between [`get_remaining_len`](StorageRead::remaining_len) and the protocol's file chunk size.
    fn read_chunk(&mut self, dst: &mut [u8]) -> anyhow::Result<()> {
        self.read_exact(dst)
    }
}

impl<T> Storage for T where T: StorageRead + StorageWrite + StorageSeek + StorageRename + Debug {}

pub trait StorageRename {
    /// Renames the underlying storage file.
    ///
    /// This may be required for some file transfer protocols.
    fn rename_file(&mut self, _name: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

/// A `no_std`-friendly copy of the [`std::io::Read`] trait.
pub trait StorageRead {
    /// Returns the reamining length of the underlying buffer.
    ///
    /// This method can be used by the caller to determine the correct size of the `dst` argument to [`read_exact`](StorageRead::read_exact).
    fn remaining_len(&mut self) -> anyhow::Result<usize>;

    /// A `no_std`-friendly copy of [`std::io::Read::read`]
    fn read(&mut self, dst: &mut [u8]) -> Result<usize, Error>;

    /// A `no_std`-friendly copy of [`std::io::Read::read_exact`]
    fn read_exact(&mut self, mut dst: &mut [u8]) -> anyhow::Result<()> {
        while !dst.is_empty() {
            match self.read(dst) {
                Ok(0) => break,
                Ok(n) => {
                    dst = &mut dst[n..];
                }
                Err(e) => match e {
                    Error::Other { context } if context.context() == "interrupted" => {}
                    _ => Err(e)?,
                },
            }
        }
        if !dst.is_empty() {
            Err(anyhow!("failed to fill whole buffer"))
        } else {
            Ok(())
        }
    }
}

/// A `no_std`-friendly copy of the [`std::io::Write`] trait.
pub trait StorageWrite {
    /// A `no_std`-friendly copy of [`std::io::Write::write_all`].
    fn write_all(&mut self, src: &[u8]) -> anyhow::Result<()>;
}

/// A `no_std`-friendly copy of the [`std::io::Seek`] trait.
pub trait StorageSeek {
    /// A `no_std`-friendly copy of [`std::io::Seek::seek`].
    ///
    /// `pos` is specified using an *absolute* value.
    fn seek(&mut self, pos: usize) -> anyhow::Result<usize>;
}
