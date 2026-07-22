use core::time::Duration;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{BufReader, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use anyhow::{Context as _, anyhow, bail};
use ironvnc::core::{StaticName, WriteBuf, cast_int};
use ironvnc::file_transfer::{
    Container, FileSystemProvider, FileTimes, FileTransferStorage, OffsetDateTime, Storage, StorageAdvance,
    StorageRead, StorageRename, StorageWrite, ZipArchiver,
};
use native_dialog::FileDialogBuilder;
use tracing::{debug, trace};
use zip::write::SimpleFileOptions;

/// A [`FileSystemProvider`] implementation.
#[derive(Debug, Clone)]
pub struct NativeFileSystemProvider;

impl FileSystemProvider for NativeFileSystemProvider {
    fn create_storage(&self, file_name: &str) -> anyhow::Result<FileTransferStorage> {
        let dir_selector = FileDialogBuilder::default().open_single_dir();
        if let Some(folder_path) = dir_selector.show()? {
            let path = PathBuf::from(file_name);
            let path = folder_path.join(path.as_path());

            let file = File::options()
                .read(true)
                .create(true)
                .write(true)
                .truncate(false)
                .open(path.as_path())
                .with_context(|| format!("couldn't create a file at `{}`", path.display()))?;

            trace!(?path, "Created a file");

            Ok(Box::new(FileStorage {
                file: BufReader::new(file),
                path,
            }))
        } else {
            Err(anyhow!("user declined selection of the folder"))
        }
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

    fn remove_storage(&self, storage: &mut FileTransferStorage) -> anyhow::Result<()> {
        let path = storage.path()?;
        fs::remove_file(Path::new(path.as_str())).with_context(|| format!("failed to remove {path}"))?;

        Ok(())
    }

    fn create_directory(&self, name: &str) -> anyhow::Result<Box<dyn Container>> {
        let path = Path::new(name);
        fs::create_dir(path)?;

        Ok(Box::new(Folder { path: path.to_owned() }))
    }

    fn open_directory(&self, path: &str) -> anyhow::Result<Box<dyn Container>> {
        let path = PathBuf::from(path);
        if !path.is_dir() {
            bail!("{} is not a directory", path.display());
        }

        Ok(Box::new(Folder { path }))
    }

    fn is_directory(&self, path: &str) -> bool {
        Path::new(path).is_dir()
    }

    fn join(&self, parent: &str, path: &str) -> anyhow::Result<String> {
        let new_path = PathBuf::from(parent).join(path);

        Ok(new_path
            .to_str()
            .with_context(|| format!("{} is not valid UTF-8 string", new_path.display()))?
            .to_owned())
    }

    fn file_name<'a>(&self, path: &'a str) -> Option<&'a str> {
        Path::new(path).file_name().and_then(OsStr::to_str)
    }

    fn boxed_clone(&self) -> Box<dyn FileSystemProvider> {
        Box::new(self.clone())
    }
}

struct Folder {
    path: PathBuf,
}

impl Container for Folder {
    fn path(&self) -> Option<String> {
        self.path.as_path().as_os_str().to_str().map(str::to_owned)
    }

    fn file_name(&self) -> Option<String> {
        self.path
            .as_path()
            .file_name()
            .and_then(OsStr::to_str)
            .map(str::to_owned)
    }

    fn boxed_clone(&self) -> Box<dyn Container> {
        Box::new(Folder {
            path: self.path.clone(),
        })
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

    fn read_to_end(&mut self, dst: &mut WriteBuf) -> anyhow::Result<()> {
        let mut buf = Vec::new();
        self.file.read_to_end(&mut buf)?;
        dst.write_slice(buf.as_slice());

        Ok(())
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
            let unix_timestamp = time.unix_timestamp();
            SystemTime::UNIX_EPOCH
                + if unix_timestamp.is_positive() {
                    let unix_timestamp = u64::try_from(unix_timestamp).expect("timestamp is known to not be negative");
                    Duration::from_secs(unix_timestamp)
                } else {
                    Duration::from_secs(0)
                }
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
        let modified_seconds = modified.duration_since(SystemTime::UNIX_EPOCH)?.as_secs();
        let modified_seconds = i64::try_from(modified_seconds).context("modified time can't fit inside i64")?;
        Ok(OffsetDateTime::from_unix_timestamp(modified_seconds)?)
    }

    fn size(&self) -> anyhow::Result<usize> {
        let file_size = cast_int!(
            self.file.get_ref().metadata().context("fetch file's metadata")?.len(),
            "file_size"
        )?;

        Ok(file_size)
    }

    fn path(&self) -> anyhow::Result<String> {
        self.path
            .as_path()
            .to_str()
            .map(str::to_owned)
            .with_context(|| format!("{} is a non UTF-8 path", self.path.display()))
    }

    fn parent(&self) -> anyhow::Result<String> {
        let parent = self
            .path
            .parent()
            .with_context(|| format!("can't extract base path from {}", self.path.display()))?;

        let parent = parent
            .to_str()
            .with_context(|| format!("{} is not valid UTF-8 string", parent.display()))?
            .to_owned();

        Ok(parent)
    }
}

#[derive(Copy, Clone)]
pub struct NativeZipArchiver;

impl NativeZipArchiver {
    // This threshold value is set by the `zip` library. If the file size exceeds the threshold,
    // the `large_file` flag in `SimpleFileOptions` must be set, otherwise the archiving will fail.
    //
    // Reference: https://docs.rs/zip/2.1.6/zip/constant.ZIP64_BYTES_THR.html
    fn is_file_large(file_size: u64) -> bool {
        file_size > zip::ZIP64_BYTES_THR
    }
}

impl ZipArchiver for NativeZipArchiver {
    fn zip_directory(&mut self, directory: Box<dyn Container>, file_name: &str) -> anyhow::Result<FileTransferStorage> {
        let archive_path = directory.path().context("failed to get folder path")?;
        let folder_name = directory.file_name().context("failed to get folder name")?;
        let walkdir = walkdir::WalkDir::new(archive_path.as_str());
        let prefix_buf = PathBuf::from(archive_path.clone());

        let prefix = archive_path.strip_suffix(&folder_name).unwrap_or("");
        let archive_path = format!("{prefix}{file_name}");

        let archive_file = File::create(archive_path.as_str())?;

        let mut archive = zip::ZipWriter::new(archive_file);
        let mut options = SimpleFileOptions::default();

        for entry in walkdir.into_iter() {
            let entry = entry?;
            let path = entry.path();
            let name = path.strip_prefix(prefix_buf.as_path()).with_context(|| {
                format!(
                    "failed to strip prefix `{prefix}` from `{path}`",
                    prefix = prefix,
                    path = path.display()
                )
            })?;
            let name = name
                .to_str()
                .map(str::to_owned)
                .with_context(|| format!("{} is a non UTF-8 path", name.display()))?;

            let file_size = entry.metadata()?.len();
            options = options.large_file(Self::is_file_large(file_size));

            if !entry.file_type().is_dir() {
                archive.start_file(name, options)?;

                let mut file = File::open(path)?;
                std::io::copy(&mut file, &mut archive)?;
            } else {
                archive.add_directory(name, options)?;
            }

            trace!(?path, "added the to the zip archive");
        }

        let file = File::options()
            .read(true)
            .open(&archive_path)
            .with_context(|| format!("couldn't open a zipped file `{archive_path}`"))?;

        Ok(Box::new(FileStorage {
            file: BufReader::new(file),
            path: PathBuf::from(archive_path),
        }))
    }

    fn unzip_directory(&mut self, data: &[u8], directory: Box<dyn Container>) -> anyhow::Result<()> {
        let cursor = {
            #[expect(
                clippy::std_instead_of_core,
                reason = "`io` module as part of `core` is still in nightly
         (see https://github.com/rust-lang/rust/issues/154046), but clippy falsely complains about it"
            )]
            {
                std::io::Cursor::new(data)
            }
        };
        zip::ZipArchive::new(cursor)?.extract(directory.path().context("failed to get the folder path")?)?;

        Ok(())
    }

    fn boxed_clone(&self) -> Box<dyn ZipArchiver> {
        Box::new(NativeZipArchiver {})
    }
}
