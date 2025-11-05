use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use ironvnc_core::WriteBuf;
use ironvnc_file_transfer::{
    Container, FileSystemProvider, FileTimes, FileTransferStorage, OffsetDateTime, Storage, StorageAdvance,
    StorageRead, StorageRename, StorageWrite,
};
use ironvnc_session::SessionResult;

#[derive(Debug, Default, Clone)]
pub struct InMemoryFileSystemProvider {
    pub storage: InMemoryStorage,
}

impl FileSystemProvider for InMemoryFileSystemProvider {
    fn create_storage(&self, _: &str) -> anyhow::Result<FileTransferStorage> {
        Ok(Box::new(self.storage.clone()))
    }

    fn open_storage(&self, _: &str) -> anyhow::Result<FileTransferStorage> {
        Ok(Box::new(self.storage.clone()))
    }

    fn remove_storage(&self, _: &mut FileTransferStorage) -> SessionResult<()> {
        Ok(())
    }

    fn create_directory(&self, name: &str) -> SessionResult<Box<dyn Container>> {
        Ok(Box::new(Folder {
            path: PathBuf::from(name),
        }))
    }

    fn open_directory(&self, path: &str) -> SessionResult<Box<dyn Container>> {
        Ok(Box::new(Folder {
            path: PathBuf::from(path),
        }))
    }

    fn is_directory(&self, path: &str) -> bool {
        path.ends_with("dir")
    }

    fn join(&self, parent: &str, path: &str) -> SessionResult<String> {
        Ok(Path::new(parent)
            .join(path)
            .to_str()
            .with_context(|| format!("failed to join {parent} with {path}"))?
            .to_owned())
    }

    fn file_name<'a>(&self, path: &'a str) -> Option<&'a str> {
        Path::new(path).file_name().and_then(OsStr::to_str)
    }

    fn boxed_clone(&self) -> Box<dyn FileSystemProvider> {
        Box::new(self.clone())
    }
}

#[derive(Debug, Default, Clone)]
struct Folder {
    path: PathBuf,
}

impl Container for Folder {
    fn path(&self) -> Option<String> {
        self.path.as_path().as_os_str().to_str().map(ToString::to_string)
    }

    fn file_name(&self) -> Option<String> {
        self.path.file_name().and_then(OsStr::to_str).map(ToString::to_string)
    }

    fn boxed_clone(&self) -> Box<dyn Container> {
        Box::new(Folder {
            path: self.path.clone(),
        })
    }
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryStorage {
    buffer: WriteBuf,
    pos: usize,
}

impl InMemoryStorage {
    pub fn new(buffer: WriteBuf) -> Self {
        InMemoryStorage { buffer, pos: 0 }
    }

    pub fn filled(&self) -> &[u8] {
        self.buffer.filled()
    }
}

impl StorageRead for InMemoryStorage {
    fn read_exact(&mut self, dst: &mut [u8]) -> anyhow::Result<()> {
        let available = usize::min(dst.len(), self.buffer.filled_len() - self.pos);
        if available < dst.len() {
            bail!(
                "trying to read more bytes than available(available: {available}, buffer size: {})",
                dst.len()
            );
        }

        dst[..].copy_from_slice(&self.buffer.filled()[self.pos..][..available]);
        self.pos += available;

        Ok(())
    }

    fn read_to_end(&mut self, dst: &mut WriteBuf) -> SessionResult<()> {
        let available = self.buffer.filled_len() - self.pos;
        dst.write_slice(&self.buffer.filled()[self.pos..][..available]);
        self.pos += available;

        Ok(())
    }
}

impl StorageWrite for InMemoryStorage {
    fn write_all(&mut self, src: &[u8]) -> SessionResult<()> {
        self.buffer.write_slice(src);

        Ok(())
    }
}

impl StorageAdvance for InMemoryStorage {
    fn advance(&mut self, _: usize) -> SessionResult<usize> {
        Ok(0)
    }

    fn rewind(&mut self) -> SessionResult<()> {
        self.pos = 0;

        Ok(())
    }
}

impl StorageRename for InMemoryStorage {}

impl Storage for InMemoryStorage {
    fn set_times(&mut self, _: FileTimes) -> SessionResult<()> {
        Ok(())
    }

    fn modified(&self) -> SessionResult<OffsetDateTime> {
        Ok(OffsetDateTime::UNIX_EPOCH)
    }

    fn size(&self) -> SessionResult<usize> {
        Ok(self.buffer.filled_len())
    }

    fn path(&self) -> SessionResult<String> {
        Ok(r"C:\Users\user\Desktop\test".to_owned())
    }

    fn parent(&self) -> SessionResult<String> {
        Ok(r"C:\Users\user\Desktop".to_owned())
    }
}

#[derive(Debug, Copy, Clone)]
pub struct FailingFileSystemAPIProvider;

impl FileSystemProvider for FailingFileSystemAPIProvider {
    fn create_storage(&self, file_name: &str) -> anyhow::Result<FileTransferStorage> {
        bail!("failed to create {file_name}");
    }

    fn open_storage(&self, path: &str) -> anyhow::Result<FileTransferStorage> {
        bail!("failed to open {path}");
    }

    fn remove_storage(&self, storage: &mut FileTransferStorage) -> SessionResult<()> {
        bail!("failed to remove {:?}", storage.path());
    }

    fn create_directory(&self, name: &str) -> SessionResult<Box<dyn Container>> {
        bail!("failed to create {name}");
    }

    fn open_directory(&self, path: &str) -> SessionResult<Box<dyn Container>> {
        bail!("failed to open {path}");
    }

    fn is_directory(&self, path: &str) -> bool {
        path.ends_with("dir")
    }

    fn join(&self, parent: &str, path: &str) -> SessionResult<String> {
        bail!("failed to join {parent} with {path}");
    }

    fn file_name<'a>(&self, _path: &'a str) -> Option<&'a str> {
        None
    }

    fn boxed_clone(&self) -> Box<dyn FileSystemProvider> {
        Box::new(FailingFileSystemAPIProvider)
    }
}

#[derive(Debug, Default, Clone)]
pub struct FileSystemProviderWithFailingStorage {
    pub storage: FailingStorage,
}

impl FileSystemProvider for FileSystemProviderWithFailingStorage {
    fn create_storage(&self, _: &str) -> anyhow::Result<FileTransferStorage> {
        Ok(Box::new(self.storage.clone()))
    }

    fn open_storage(&self, _: &str) -> anyhow::Result<FileTransferStorage> {
        Ok(Box::new(self.storage.clone()))
    }

    fn remove_storage(&self, _: &mut FileTransferStorage) -> SessionResult<()> {
        Ok(())
    }

    fn create_directory(&self, name: &str) -> SessionResult<Box<dyn Container>> {
        Ok(Box::new(Folder {
            path: PathBuf::from(name),
        }))
    }

    fn open_directory(&self, path: &str) -> SessionResult<Box<dyn Container>> {
        Ok(Box::new(Folder {
            path: PathBuf::from(path),
        }))
    }

    fn is_directory(&self, path: &str) -> bool {
        path.ends_with("dir")
    }

    fn join(&self, parent: &str, path: &str) -> SessionResult<String> {
        Ok(Path::new(parent)
            .join(path)
            .to_str()
            .with_context(|| format!("failed to join {parent} with {path}"))?
            .to_owned())
    }

    fn file_name<'a>(&self, path: &'a str) -> Option<&'a str> {
        Path::new(path).file_name().and_then(OsStr::to_str)
    }

    fn boxed_clone(&self) -> Box<dyn FileSystemProvider> {
        Box::new(self.clone())
    }
}

#[derive(Debug, Clone, Default)]
pub struct FailingStorage {
    pub size: usize,
}

impl StorageRead for FailingStorage {
    fn read_exact(&mut self, _: &mut [u8]) -> SessionResult<()> {
        bail!("failed to read");
    }

    fn read_to_end(&mut self, _: &mut WriteBuf) -> SessionResult<()> {
        bail!("failed to read");
    }
}

impl StorageWrite for FailingStorage {
    fn write_all(&mut self, _: &[u8]) -> SessionResult<()> {
        bail!("failed to write");
    }
}

impl StorageAdvance for FailingStorage {
    fn advance(&mut self, _: usize) -> SessionResult<usize> {
        bail!("failed to advance");
    }

    fn rewind(&mut self) -> SessionResult<()> {
        bail!("failed to rewind");
    }
}

impl StorageRename for FailingStorage {}

impl Storage for FailingStorage {
    fn set_times(&mut self, _: FileTimes) -> SessionResult<()> {
        bail!("failed to set times");
    }

    fn modified(&self) -> SessionResult<OffsetDateTime> {
        Ok(OffsetDateTime::UNIX_EPOCH)
    }

    fn size(&self) -> SessionResult<usize> {
        Ok(self.size)
    }

    fn path(&self) -> SessionResult<String> {
        bail!("failed to get path");
    }

    fn parent(&self) -> SessionResult<String> {
        bail!("failed to get parent");
    }
}
