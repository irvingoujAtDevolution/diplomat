use anyhow::bail;
use ironvnc_core::WriteBuf;
use ironvnc_file_transfer::{Container, FileTransferStorage, ZipArchiver};
use ironvnc_session::SessionResult;

use crate::mock::InMemoryStorage;

#[derive(Debug, Default, Clone)]
pub struct MockZipArchiver {
    buffer: WriteBuf,
}

impl MockZipArchiver {
    pub fn new(buffer: WriteBuf) -> Self {
        MockZipArchiver { buffer }
    }
}

impl ZipArchiver for MockZipArchiver {
    fn zip_directory(&mut self, _: Box<dyn Container>, _: &str) -> SessionResult<FileTransferStorage> {
        Ok(Box::new(InMemoryStorage::new(self.buffer.clone())))
    }

    fn unzip_directory(&mut self, _: &[u8], _: Box<dyn Container>) -> SessionResult<()> {
        Ok(())
    }

    fn boxed_clone(&self) -> Box<dyn ZipArchiver> {
        Box::new(self.clone())
    }
}

#[derive(Debug, Default, Clone)]
pub struct FailingZipArchiver;

impl ZipArchiver for FailingZipArchiver {
    fn zip_directory(&mut self, _: Box<dyn Container>, file_name: &str) -> SessionResult<FileTransferStorage> {
        bail!("failed to zip {:?}", file_name);
    }

    fn unzip_directory(&mut self, _: &[u8], directory: Box<dyn Container>) -> SessionResult<()> {
        bail!("failed to unzip {:?}", directory.path());
    }

    fn boxed_clone(&self) -> Box<dyn ZipArchiver> {
        Box::new(self.clone())
    }
}
