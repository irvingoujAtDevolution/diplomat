use std::fs::{self, File};
use std::io::{BufReader, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use anyhow::Context;
use ironvnc::core::{cast_int, StaticName};
use ironvnc::file_transfer::{
    FileSystemProvider, FileTimes, FileTransferStorage, OffsetDateTime, Storage, StorageAdvance, StorageRead,
    StorageRename, StorageWrite,
};

/// A [`FileSystemProvider`] implementation.
#[derive(Debug, Clone)]
pub struct NativeFileSystemProvider {
    pub save_to: PathBuf,
}

impl FileSystemProvider for NativeFileSystemProvider {
    fn create_storage(&self, name: &str) -> anyhow::Result<FileTransferStorage> {
        let path = PathBuf::from(name);

        let path = self.save_to.join(path.as_path());
        let file = File::options()
            .read(true)
            .create(true)
            .append(true)
            .open(path.as_path())
            .with_context(|| format!("couldn't create a file at `{}`", path.display()))?;

        debug!(?path, "Created a file");

        Ok(Box::new(FileStorage {
            file: BufReader::new(file),
            path,
        }))
    }

    fn open_storage(&self, path: &str) -> anyhow::Result<FileTransferStorage> {
        let path = PathBuf::from(path);

        let file = File::options()
            .read(true)
            .open(path.as_path())
            .with_context(|| format!("couldn't open a file at `{}`", path.display()))?;

        debug!(?path, "Opened a file");

        Ok(Box::new(FileStorage {
            file: BufReader::new(file),
            path,
        }))
    }

    fn boxed_clone(&self) -> Box<dyn FileSystemProvider> {
        Box::new(self.clone())
    }
}

/// A file-based storage for file transfer. Uses [`File`] as inner buffer.
#[derive(Debug)]
pub struct FileStorage {
    file: BufReader<File>,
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
    fn read_exact(&mut self, dst: &mut [u8]) -> anyhow::Result<()> {
        self.file.read_exact(dst).map_err(|err| err.into())
    }
}

impl StorageWrite for FileStorage {
    fn write_all(&mut self, src: &[u8]) -> anyhow::Result<()> {
        self.file.get_mut().write_all(src).context("write to file")
    }
}

impl StorageAdvance for FileStorage {
    fn advance(&mut self, pos: usize) -> anyhow::Result<usize> {
        let seek_pos = cast_int!(pos, "seek_pos")?;

        let new_pos = cast_int!(
            self.file.seek(SeekFrom::Current(seek_pos)).context("seek file")?,
            "new pos"
        )?;

        Ok(new_pos)
    }

    fn rewind(&mut self) -> anyhow::Result<()> {
        self.file.rewind().map_err(|err| err.into())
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

        self.file.get_mut().set_times(std_times).context("File::set_times")
    }

    fn modified(&self) -> anyhow::Result<OffsetDateTime> {
        let metadata = self.file.get_ref().metadata().context("failed to access metadata")?;
        let modified = metadata.modified().context("failed to get modified")?;
        Ok(OffsetDateTime::from_unix_timestamp(
            modified.duration_since(SystemTime::UNIX_EPOCH)?.as_secs() as i64,
        )?)
    }

    fn size(&self) -> anyhow::Result<usize> {
        let file_size = cast_int!(
            self.file.get_ref().metadata().context("fetch file's metadata")?.len(),
            "file_size"
        )?;

        Ok(file_size)
    }
}
