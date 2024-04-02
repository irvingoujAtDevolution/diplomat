use std::fs::{self, File};
use std::io::{ErrorKind, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use anyhow::Context;
use ironvnc::core::{cast_int, Error, ErrorContext, StaticName};
use ironvnc::file_transfer::{
    FileTimes, FileTransferStorage, OffsetDateTime, Storage, StorageAdvance, StorageFactory, StorageRead,
    StorageRename, StorageWrite,
};

/// A [`StorageFactory`] implementation.
#[derive(Debug, Clone)]
pub struct FileStorageFactory {
    pub save_to: PathBuf,
}

impl StorageFactory for FileStorageFactory {
    fn create_storage(&self, name: &str) -> Result<FileTransferStorage, Error> {
        let path = PathBuf::from(name);

        let path = self.save_to.join(path.as_path());
        let file = File::options()
            .read(true)
            .create(true)
            .append(true)
            .open(path.as_path())
            .map_err(|e| Error::Other {
                context: ErrorContext::new("can't create a file at the provided path").with_reason(e.to_string()),
            })?;

        debug!(?path, "Created a file");

        Ok(Box::new(FileStorage { file, path }))
    }

    fn open_storage(&self, path: &str) -> Result<FileTransferStorage, Error> {
        let path = PathBuf::from(path);

        let file = File::options()
            .read(true)
            .open(path.as_path())
            .map_err(|e| Error::Other {
                context: ErrorContext::new("can't open a file at the provided path").with_reason(e.to_string()),
            })?;

        debug!(?path, "Opened a file");

        Ok(Box::new(FileStorage { file, path }))
    }

    fn boxed_clone(&self) -> Box<dyn StorageFactory> {
        Box::new(self.clone())
    }
}

/// A file-based storage for file transfer. Uses [`File`] as inner buffer.
#[derive(Debug)]
pub struct FileStorage {
    file: File,
    path: PathBuf,
}

impl StaticName for FileStorage {
    const NAME: &'static str = "FileStorage";
}

impl StorageRename for FileStorage {
    /// Some file transfer protocols may like to rename the underlying file.
    fn rename_file(&mut self, name: &str) -> anyhow::Result<()> {
        let mut new_path = self.path.clone();
        new_path.set_file_name(name);

        fs::rename(self.path.as_path(), new_path.as_path()).context("rename file")?;

        self.path = new_path;

        Ok(())
    }
}

impl StorageRead for FileStorage {
    fn read(&mut self, dst: &mut [u8]) -> Result<usize, Error> {
        self.file.read(dst).map_err(|e| match e.kind() {
            ErrorKind::Interrupted => Error::Other {
                context: ErrorContext::new("interrupted"),
            },
            _ => Error::Other {
                context: ErrorContext::new("error while reading data from a file").with_reason(e.to_string()),
            },
        })
    }
}

impl StorageWrite for FileStorage {
    fn write_all(&mut self, src: &[u8]) -> anyhow::Result<()> {
        self.file.write_all(src).context("write to file")
    }
}

impl StorageAdvance for FileStorage {
    fn advance(&mut self, pos: usize) -> anyhow::Result<usize> {
        let seek_pos = cast_int!(pos, "Seek: position")?;

        let new_pos = cast_int!(
            self.file.seek(SeekFrom::Current(seek_pos)).context("seek file")?,
            "new pos"
        )?;

        Ok(new_pos)
    }
}

impl Storage for FileStorage {
    fn set_times(&mut self, times: FileTimes) -> anyhow::Result<()> {
        let offset_date_time_to_system_time = |time: OffsetDateTime| -> SystemTime {
            SystemTime::UNIX_EPOCH + Duration::from_secs(time.unix_timestamp() as u64)
        };

        let mut std_times = fs::FileTimes::new();

        std_times = if let Some(accessed) = times.accessed().map(offset_date_time_to_system_time) {
            std_times.set_accessed(accessed)
        } else {
            std_times
        };

        std_times = if let Some(modified) = times.modified().map(offset_date_time_to_system_time) {
            std_times.set_modified(modified)
        } else {
            std_times
        };

        self.file.set_times(std_times).context("File::set_times")
    }

    fn modified(&self) -> anyhow::Result<OffsetDateTime> {
        let metadata = self.file.metadata().context("failed to access metadata")?;
        let modified = metadata.modified().context("failed to get modified")?;
        Ok(OffsetDateTime::from_unix_timestamp(
            modified.duration_since(SystemTime::UNIX_EPOCH)?.as_secs() as i64,
        )?)
    }

    fn size(&self) -> anyhow::Result<usize> {
        let file_size = cast_int!(
            self.file.metadata().context("fetch file's metadata")?.len(),
            "Storage::size"
        )?;

        Ok(file_size)
    }
}
