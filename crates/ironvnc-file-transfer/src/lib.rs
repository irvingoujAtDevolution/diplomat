#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

mod win_path;
pub use win_path::*;

pub mod action;

mod win_path_buf;
pub use win_path_buf::*;

extern crate alloc;

use alloc::boxed::Box;
use core::any::Any;
use core::fmt::Debug;

use ironvnc_core::WriteBuf;
pub use time::{Date, Month, OffsetDateTime, Time};

// TODO: Use core::io::Error in this module once it's release in 1.81

pub type FileTransferStorage = Box<dyn Storage + Send + Sync + 'static>;

///  A file system API that a user needs to pass to get a working file transfer session.
pub trait FileSystemProvider: Send + Sync + Debug {
    /// Returns [`Storage`] of created or opened (if it exists) file at the given `path`.
    fn create_storage(&self, file_name: &str) -> anyhow::Result<FileTransferStorage>;

    /// Returns [`Storage`] of opened file at the given `path`.
    /// The file must exist, otherwise an error is expected.
    fn open_storage(&self, path: &str) -> anyhow::Result<FileTransferStorage>;

    /// Removes given [`Storage`]. The file must exist, otherwise an error is expected.
    fn remove_storage(&self, storage: &mut FileTransferStorage) -> anyhow::Result<()>;

    /// Creates a [`Container`] with the given `name`.
    fn create_directory(&self, name: &str) -> anyhow::Result<Box<dyn Container>>;

    /// Opens a directory at the given `path`. The directory must exist, otherwise an error is expected.
    fn open_directory(&self, path: &str) -> anyhow::Result<Box<dyn Container>>;

    /// Checks, whether the file at the given `path` is a directory.
    fn is_directory(&self, path: &str) -> bool;

    /// Creates a String with `path` adjoined to `parent`.
    fn join(&self, parent: &str, path: &str) -> anyhow::Result<String>;

    /// Returns the final component of the `Path`, if there is one.
    ///
    /// If the path is a normal file, this is the file name. If it's the path of a directory, this
    /// is the directory name.
    ///
    /// Returns [`None`] if the path terminates in `..`.
    fn file_name<'a>(&self, path: &'a str) -> Option<&'a str>;

    /// Creates a boxed clone of the current [`FileSystemAPIProvider`].
    fn boxed_clone(&self) -> Box<dyn FileSystemProvider>;
}

impl Clone for Box<dyn FileSystemProvider> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

/// A trait that represents a folder API for the `no_std` environment.
pub trait Container {
    /// Retrieves the [path][`String`] associated with the container.
    fn path(&self) -> Option<String>;

    /// Retrieves the [file name][`String`] associated with the container.
    fn file_name(&self) -> Option<String>;

    /// Creates a boxed clone of the current [`Container`].
    fn boxed_clone(&self) -> Box<dyn Container>;
}

impl Clone for Box<dyn Container> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

/// File storage interface.
pub trait Storage: StorageRead + StorageWrite + StorageAdvance + StorageRename + Any + Debug {
    /// Changes the timestamps of the underlying file.
    fn set_times(&mut self, times: FileTimes) -> anyhow::Result<()>;

    /// Returns the last modification time.
    fn modified(&self) -> anyhow::Result<OffsetDateTime>;

    /// Returns the file size.
    fn size(&self) -> anyhow::Result<usize>;

    /// Returns the file path.
    fn path(&self) -> anyhow::Result<String>;

    /// Returns the path to the parent directory of `self`.
    fn parent(&self) -> anyhow::Result<String>;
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

    /// A `no_std`-friendly copy of [`std::io::Read::read_to_end`].
    fn read_to_end(&mut self, dst: &mut WriteBuf) -> anyhow::Result<()>;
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

/// A `no_std` version of [`std::fs::FileTimes`][Source].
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

    #[must_use]
    pub fn set_accessed(mut self, accessed: OffsetDateTime) -> Self {
        self.accessed = Some(accessed);
        self
    }

    pub fn accessed(&self) -> Option<OffsetDateTime> {
        self.accessed
    }

    #[must_use]
    pub fn set_modified(mut self, modified: OffsetDateTime) -> Self {
        self.modified = Some(modified);
        self
    }

    pub fn modified(&self) -> Option<OffsetDateTime> {
        self.modified
    }
}

/// A zip archiver API that a user needs to pass to get a working directory transfer
/// over UltraVNC file transfer session.
pub trait ZipArchiver: Send + Sync {
    /// Creates a zip archive of the `directory`.
    ///
    /// # Parameters
    /// - `directory`: [`Container`] with the directory to be archived.
    /// - `file_name`: name of the archive.
    fn zip_directory(&mut self, directory: Box<dyn Container>, file_name: &str) -> anyhow::Result<FileTransferStorage>;

    /// Creates a directory from the zipped archive's data.
    ///
    /// # Parameters
    /// - `data`: an array of bytes of the zipped archive.
    /// - `directory`: [`Container`] with the directory to be archived.
    fn unzip_directory(&mut self, data: &[u8], directory: Box<dyn Container>) -> anyhow::Result<()>;

    /// Creates a boxed clone of the current [`ZipArchiver`].
    fn boxed_clone(&self) -> Box<dyn ZipArchiver>;
}
impl Clone for Box<dyn ZipArchiver> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}
