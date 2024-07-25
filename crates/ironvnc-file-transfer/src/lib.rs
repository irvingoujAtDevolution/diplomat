#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::boxed::Box;
use core::fmt::Debug;

use ironvnc_core::AsAny;
pub use time::{Date, Month, OffsetDateTime, Time};

pub type FileTransferStorage = Box<dyn Storage + Send + Sync + 'static>;

///  A file system API that a user needs to pass to get a working file transfer session.
pub trait FileSystemProvider: Send + Sync + Debug {
    /// Returns [`Storage`] of created or opened (if it exists) file at the given `path`.
    fn create_storage(&self, file_name: &str) -> anyhow::Result<FileTransferStorage>;

    /// Returns [`Storage`] of opened file at the given `path`.
    /// The file must exist, otherwise an error is expected.
    fn open_storage(&self, path: &str) -> anyhow::Result<FileTransferStorage>;

    fn boxed_clone(&self) -> Box<dyn FileSystemProvider>;
}

impl Clone for Box<dyn FileSystemProvider> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

/// File storage interface.
pub trait Storage: StorageRead + StorageWrite + StorageAdvance + StorageRename + AsAny + Debug {
    /// Changes the timestamps of the underlying file.
    fn set_times(&mut self, times: FileTimes) -> anyhow::Result<()>;

    /// Returns the last modification time.
    fn modified(&self) -> anyhow::Result<OffsetDateTime>;

    /// Returns file size.
    fn size(&self) -> anyhow::Result<usize>;
}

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
    /// A `no_std`-friendly copy of [`std::io::Read::read_exact`].
    fn read_exact(&mut self, dst: &mut [u8]) -> anyhow::Result<()>;
}

/// A `no_std`-friendly copy of the [`std::io::Write`] trait.
pub trait StorageWrite {
    /// A `no_std`-friendly copy of [`std::io::Write::write_all`].
    fn write_all(&mut self, src: &[u8]) -> anyhow::Result<()>;
}

/// A `no_std`-friendly trait to move the storage position.
pub trait StorageAdvance {
    /// Shift the current file position by `pos` forward.
    /// Returns the new position.
    fn advance(&mut self, pos: usize) -> anyhow::Result<usize>;

    /// Set the current file position to the beginning.
    fn rewind(&mut self) -> anyhow::Result<()>;
}

/// A `no_std` version of [`std::fs::FileTimes`](Source).
///
/// [Source]: https://doc.rust-lang.org/std/fs/struct.FileTimes.html
#[derive(Debug, Default, Copy, Clone)]
pub struct FileTimes {
    accessed: Option<OffsetDateTime>,
    modified: Option<OffsetDateTime>,
}

impl FileTimes {
    pub fn new() -> Self {
        Default::default()
    }

    pub fn set_accessed(mut self, accessed: OffsetDateTime) -> Self {
        self.accessed = Some(accessed);
        self
    }

    pub fn accessed(&self) -> Option<OffsetDateTime> {
        self.accessed
    }

    pub fn set_modified(mut self, modified: OffsetDateTime) -> Self {
        self.modified = Some(modified);
        self
    }

    pub fn modified(&self) -> Option<OffsetDateTime> {
        self.modified
    }
}
