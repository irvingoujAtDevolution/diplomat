use std::borrow::Cow;
use std::ffi::OsStr;
use std::fmt::Debug;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context};
use ironultravnc_impl::{
    ultra_file_transfer_chunk_checksum, DirectoryDownloadAction, FileDownloadAction, FileTransferAbortAction,
    FileTransferSendNextChunkAction, FileTransferSessionEndAction, FileTransferSessionOpenAction,
    FileTransferUploadAction, UltraFileTransferCtx, UltraPreset, ULTRA_FT_BLOCK_SIZE,
};
use ironultravnc_pdu::file_transfer::UltraFileTransfer::SessionEnd;
use ironultravnc_pdu::file_transfer::{
    Abort, FileAcceptHeader, FileAcceptHeaderStatus, FileChecksums, FileHeader, FilePacket, FileStatus,
    FileTransferAccess, FileTransferRequest, SystemTime, UltraFileTransfer, UltraFileTransferHeaderResponse,
    UltraFileTransferVersion,
};
use ironvnc_compression::zlib::{CompressionConfig, Compressor, DecompressionConfig, Decompressor};
use ironvnc_core::{Decode, Encode, PixelFormat, VncSlice, VncStr, WellDefinedPdu, WriteBuf};
use ironvnc_file_transfer::{
    Container, FileSystemProvider, FileTimes, FileTransferStorage, OffsetDateTime, Storage, StorageAdvance,
    StorageRead, StorageRename, StorageWrite, WinPathBuf, ZipArchiver,
};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;
use ironvnc_session::{
    FileTransferEvent, FileTransferKind, ReadyToProcess, Session, SessionAction, SessionEvent, SessionResult,
};
use rand_core::{OsRng, RngCore};
use rstest::rstest;

const SMALL_FILE_SIZE: usize = ULTRA_FT_BLOCK_SIZE / 2;
const BIG_FILE_SIZE: usize = 4 * ULTRA_FT_BLOCK_SIZE + ULTRA_FT_BLOCK_SIZE / 2;

#[cfg(windows)]
const HOST_PATH: &str = r"D:\";

#[cfg(not(windows))]
const HOST_PATH: &str = "/home/user/";

#[derive(Debug, Default, Clone)]
struct InMemoryFileSystemProvider {
    storage: InMemoryStorage,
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
struct InMemoryStorage {
    buffer: WriteBuf,
    pos: usize,
}

impl InMemoryStorage {
    fn new(buffer: WriteBuf) -> Self {
        InMemoryStorage { buffer, pos: 0 }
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
        Ok(r"C:\Users\user\Desktop\test".to_string())
    }

    fn parent(&self) -> SessionResult<String> {
        Ok(r"C:\Users\user\Desktop".to_owned())
    }
}

#[derive(Debug, Default, Clone)]
struct MockZipArchiver {
    buffer: WriteBuf,
}

impl MockZipArchiver {
    fn new(buffer: WriteBuf) -> Self {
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
struct FailingZipArchiver;

impl ZipArchiver for FailingZipArchiver {
    fn zip_directory(&mut self, _: Box<dyn Container>, file_name: &str) -> SessionResult<FileTransferStorage> {
        bail!("Failed to zip {:?}", file_name);
    }

    fn unzip_directory(&mut self, _: &[u8], directory: Box<dyn Container>) -> SessionResult<()> {
        bail!("Failed to unzip {:?}", directory.path());
    }

    fn boxed_clone(&self) -> Box<dyn ZipArchiver> {
        Box::new(self.clone())
    }
}

fn session_perform_action(
    session: &mut Session,
    action: impl SessionAction,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let must_poll = session.process_action(action, out, ready_to_process)?;

    let mut session_events = Vec::new();
    while let Some(event) = session.pop_event(&must_poll) {
        session_events.push(event);
    }

    let ready_to_process = session.poll_end(must_poll);

    Ok((ready_to_process, session_events))
}

fn session_input_message<'a>(
    session: &mut Session,
    msg: impl WellDefinedPdu<'a>,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let frame = msg.encode_vec()?;
    let must_poll = session.process_frame(&frame, out, ready_to_process)?;

    let mut session_events = Vec::new();
    while let Some(event) = session.pop_event(&must_poll) {
        session_events.push(event);
    }

    let ready_to_process = session.poll_end(must_poll);
    Ok((ready_to_process, session_events))
}

fn file_transfer_assert_encoded_expected_message(expected_message: UltraFileTransfer, out: &mut WriteBuf) {
    let decoded = UltraFileTransfer::decode(out.filled()).unwrap();
    assert_eq!(expected_message, decoded);

    let leftover = out.filled()[decoded.frame_length()..].to_vec();
    out.clear();
    out.write_slice(&leftover);
}

pub fn random_data(size: usize) -> Vec<u8> {
    let mut buf = vec![0; size];

    OsRng.fill_bytes(&mut buf);

    buf
}

#[derive(Default)]
struct FileDownloadTestCase {
    fs_provider: InMemoryFileSystemProvider,
    zip_archiver: MockZipArchiver,
    file_packets: Vec<FilePacket<'static>>,
    payload_size: usize,
    expected_payload: WriteBuf,
    checksums: Option<FileChecksums<'static>>,
}

fn download_empty_file() -> FileDownloadTestCase {
    FileDownloadTestCase::default()
}

fn download_plain_small_file() -> FileDownloadTestCase {
    let data = random_data(SMALL_FILE_SIZE);

    let mut expected_payload = WriteBuf::new();
    expected_payload.write_slice(&data);

    FileDownloadTestCase {
        fs_provider: InMemoryFileSystemProvider::default(),
        zip_archiver: MockZipArchiver::default(),
        file_packets: vec![FilePacket::Plain(VncSlice::from_bytes(data))],
        payload_size: expected_payload.filled_len(),
        expected_payload,
        checksums: None,
    }
}

fn download_plain_big_file() -> FileDownloadTestCase {
    let mut expected_payload = WriteBuf::new();
    expected_payload.write_slice(&random_data(BIG_FILE_SIZE));

    let mut file_packets = Vec::new();
    for chunk in expected_payload.filled().chunks(ULTRA_FT_BLOCK_SIZE) {
        file_packets.push(FilePacket::Plain(VncSlice::from_bytes(chunk.to_vec())));
    }

    FileDownloadTestCase {
        fs_provider: InMemoryFileSystemProvider::default(),
        zip_archiver: MockZipArchiver::default(),
        file_packets,
        payload_size: expected_payload.filled_len(),
        expected_payload,
        checksums: None,
    }
}

fn download_file_compressed() -> FileDownloadTestCase {
    let mut expected_payload = WriteBuf::new();
    expected_payload.write_slice(&random_data(BIG_FILE_SIZE));

    let mut compressor = Compressor::new(CompressionConfig::default().with_header());
    let mut zlib_buffer = WriteBuf::new();

    let mut file_packets = Vec::new();
    for chunk in expected_payload.filled().chunks(ULTRA_FT_BLOCK_SIZE) {
        zlib_buffer.clear();
        compressor.compress(chunk, &mut zlib_buffer).unwrap();
        compressor.reset();

        file_packets.push(FilePacket::Compressed(VncSlice::from_bytes(
            zlib_buffer.filled().to_vec(),
        )));
    }

    FileDownloadTestCase {
        fs_provider: InMemoryFileSystemProvider::default(),
        zip_archiver: MockZipArchiver::default(),
        file_packets,
        payload_size: expected_payload.filled_len(),
        expected_payload,
        checksums: None,
    }
}

fn download_delta_file_transfer() -> FileDownloadTestCase {
    let mut expected_payload = WriteBuf::new();
    expected_payload.write_slice(&random_data(BIG_FILE_SIZE));

    let mut checksums = Vec::new();
    let mut file_packets = Vec::new();
    let storage = {
        let mut predefined = WriteBuf::new();

        for chunk in expected_payload.filled().chunks(ULTRA_FT_BLOCK_SIZE).take(2) {
            checksums.push(ultra_file_transfer_chunk_checksum(chunk));
            file_packets.push(FilePacket::Delta(chunk.len() as u32));

            predefined.write_slice(chunk);
        }

        InMemoryStorage::new(predefined)
    };

    for chunk in expected_payload.filled().chunks(ULTRA_FT_BLOCK_SIZE).skip(2) {
        file_packets.push(FilePacket::Plain(VncSlice::from_bytes(chunk.to_vec())));
    }

    FileDownloadTestCase {
        fs_provider: InMemoryFileSystemProvider { storage },
        zip_archiver: MockZipArchiver::default(),
        file_packets,
        payload_size: expected_payload.filled_len(),
        expected_payload,
        checksums: Some(FileChecksums(Cow::Owned(checksums))),
    }
}

fn session_bootstrap(
    fs_provider: impl FileSystemProvider + 'static,
    zip_archiver: impl ZipArchiver + 'static,
) -> (Session, ReadyToProcess) {
    let (mut session, must_poll) = Session::builder(ServerInit {
        framebuffer_width: 1,
        framebuffer_height: 1,
        pixel_format: PixelFormat::BPP32_COMMON,
        name: "".into(),
    })
    .with_preset(UltraPreset)
    .build();

    let mut ready_to_process = session.poll_end(must_poll);
    let session_events;

    let mut out = WriteBuf::new();

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileTransferSessionOpenAction {
            fs_provider: Box::new(fs_provider),
            zip_archiver: Box::new(zip_archiver),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    file_transfer_assert_encoded_expected_message(
        UltraFileTransfer::Abort(Abort {
            permission: 0,
            version: UltraFileTransferVersion::V3,
        }),
        &mut out,
    );

    (ready_to_process, session_events) = session_input_message(
        &mut session,
        UltraFileTransfer::FileTransferAccess(FileTransferAccess { allowed: true }),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    file_transfer_assert_encoded_expected_message(UltraFileTransfer::SessionStart, &mut out);

    assert_eq!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::SessionOpened)
    );

    (session, ready_to_process)
}

#[rstest]
#[timeout(std::time::Duration::from_millis(100))]
#[case::download_empty_file(download_empty_file())]
#[case::download_plain_small_file(download_plain_small_file())]
#[case::download_plain_big_file(download_plain_big_file())]
#[case::download_file_compressed(download_file_compressed())]
#[case::download_delta_file_transfer(download_delta_file_transfer())]
fn file_download(#[case] case: FileDownloadTestCase) {
    let FileDownloadTestCase {
        fs_provider,
        zip_archiver,
        file_packets,
        payload_size,
        expected_payload,
        checksums,
    } = case;

    let (mut session, mut ready_to_process) = session_bootstrap(fs_provider, zip_archiver);
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\Desktop\test";
    let compression = false;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            compression,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = UltraFileTransfer::FileTransferRequest(FileTransferRequest {
            compression,
            path: VncStr::from_slice(path.as_bytes()),
        });

        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = UltraFileTransfer::FileHeader(FileHeader {
        path: VncStr::from_slice(path.as_bytes()),
        status: FileStatus::Opened {
            size: payload_size.try_into().unwrap(),
            timestamp: Some(SystemTime {
                year: 2024,
                month: 4,
                day: 2,
                hour: 10,
                minute: 42,
            }),
        },
    });

    (ready_to_process, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        if let Some(checksums) = checksums {
            file_transfer_assert_encoded_expected_message(UltraFileTransfer::FileChecksums(checksums), &mut out);
        }

        let expected_message = UltraFileTransferHeaderResponse::accept(payload_size.try_into().unwrap())
            .unwrap()
            .encode_vec()
            .unwrap();
        assert_eq!(out.filled(), expected_message);
        out.clear();

        let expected_event = SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: "test".to_string(),
            size: payload_size,
            kind: FileTransferKind::Download,
        });

        assert_eq!(expected_event, session_events[0],);
    }

    ready_to_process = input_file_packets(&file_packets, &mut session, ready_to_process).unwrap();

    verify_written_data(&session, &expected_payload);

    {
        (_, session_events) =
            session_input_message(&mut session, UltraFileTransfer::Eof, ready_to_process, &mut out).unwrap();
        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
            session_events[0]
        );
    }
}

#[test]
fn directory_download() {
    let FileDownloadTestCase {
        fs_provider,
        zip_archiver,
        file_packets,
        payload_size,
        expected_payload,
        checksums,
    } = FileDownloadTestCase::default();

    let (mut session, mut ready_to_process) = session_bootstrap(fs_provider, zip_archiver);
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\Desktop\test";
    let request_path = r"C:\Users\user\Desktop\[ test ]";
    let zipped_path = r"C:\Users\user\Desktop\!UVNCDIR-test.zip";
    let compression = false;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        DirectoryDownloadAction {
            path: WinPathBuf::from(path),
            compression,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = UltraFileTransfer::FileTransferRequest(FileTransferRequest {
            compression,
            path: VncStr::from_slice(request_path.as_bytes()),
        });

        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = UltraFileTransfer::FileHeader(FileHeader {
        path: VncStr::from_slice(zipped_path.as_bytes()),
        status: FileStatus::Opened {
            size: payload_size.try_into().unwrap(),
            timestamp: Some(SystemTime {
                year: 2024,
                month: 4,
                day: 2,
                hour: 10,
                minute: 42,
            }),
        },
    });

    (ready_to_process, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        if let Some(checksums) = checksums {
            file_transfer_assert_encoded_expected_message(UltraFileTransfer::FileChecksums(checksums), &mut out);
        }

        let expected_message = UltraFileTransferHeaderResponse::accept(payload_size.try_into().unwrap())
            .unwrap()
            .encode_vec()
            .unwrap();
        assert_eq!(out.filled(), expected_message);
        out.clear();

        let expected_event = SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: "!UVNCDIR-test.zip".to_string(),
            size: payload_size,
            kind: FileTransferKind::Download,
        });

        assert_eq!(expected_event, session_events[0],);
    }

    ready_to_process = input_file_packets(&file_packets, &mut session, ready_to_process).unwrap();

    verify_written_data(&session, &expected_payload);

    {
        (_, session_events) =
            session_input_message(&mut session, UltraFileTransfer::Eof, ready_to_process, &mut out).unwrap();
        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
            session_events[0]
        );
    }
}

fn input_file_packets(
    file_packets: &[FilePacket],
    session: &mut Session,
    mut ready_to_process: ReadyToProcess,
) -> SessionResult<ReadyToProcess> {
    let mut out = WriteBuf::new();
    let mut zlib_buffer = WriteBuf::new();
    let mut session_events;

    for packet in file_packets {
        let msg = UltraFileTransfer::FilePacket(packet.clone());

        (ready_to_process, session_events) = session_input_message(session, msg, ready_to_process, &mut out)?;

        {
            let packet_size = match packet {
                FilePacket::Plain(plain) => plain.len(),
                FilePacket::Compressed(compressed) => {
                    zlib_buffer.clear();

                    let mut decompressor = Decompressor::new(DecompressionConfig::default().with_header());
                    decompressor.decompress(compressed.as_bytes(), &mut zlib_buffer)?;

                    zlib_buffer.filled_len()
                }
                FilePacket::Delta(delta) => *delta as usize,
            };

            assert_eq!(
                SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk { size: packet_size }),
                session_events[0]
            );
        }
    }

    Ok(ready_to_process)
}

fn verify_written_data(session: &Session, expected_payload: &WriteBuf) {
    let ft_ctx = session.ctx.extensions.get::<UltraFileTransferCtx>().unwrap();
    let storage = ft_ctx.storage().unwrap();
    let storage = storage.as_ref().as_any().downcast_ref::<InMemoryStorage>().unwrap();

    assert_eq!(expected_payload.filled(), storage.buffer.filled())
}

#[derive(Default)]
struct FileUploadTestCase {
    fs_provider: InMemoryFileSystemProvider,
    zip_archiver: MockZipArchiver,
    payload: WriteBuf,
    should_be_compressed: bool,
    request_compression: bool,
    checksums: Option<FileChecksums<'static>>,
}

fn upload_empty_file() -> FileUploadTestCase {
    FileUploadTestCase::default()
}

fn upload_small_file() -> FileUploadTestCase {
    let mut payload = WriteBuf::new();
    payload.write_slice(&random_data(SMALL_FILE_SIZE));

    FileUploadTestCase {
        fs_provider: InMemoryFileSystemProvider {
            storage: InMemoryStorage::new(payload.clone()),
        },
        zip_archiver: MockZipArchiver::default(),
        payload,
        should_be_compressed: false,
        request_compression: false,
        checksums: None,
    }
}

fn upload_big_file() -> FileUploadTestCase {
    let mut payload = WriteBuf::new();
    payload.write_slice(&random_data(BIG_FILE_SIZE));

    FileUploadTestCase {
        fs_provider: InMemoryFileSystemProvider {
            storage: InMemoryStorage::new(payload.clone()),
        },
        zip_archiver: MockZipArchiver::default(),
        payload,
        should_be_compressed: false,
        request_compression: false,
        checksums: None,
    }
}

fn upload_compressed_file() -> FileUploadTestCase {
    use rand::distributions::{Alphanumeric, DistString};

    let mut payload = WriteBuf::new();

    // We need to use random chars generation instead of just using random data generation since
    // random data is badly compressed(the len after compression is bigger than before) and IronVNC
    // can detect it and effectively disable sending data compressed.
    let string = Alphanumeric.sample_string(&mut rand::thread_rng(), BIG_FILE_SIZE);
    payload.write_slice(string.as_bytes());

    FileUploadTestCase {
        fs_provider: InMemoryFileSystemProvider {
            storage: InMemoryStorage::new(payload.clone()),
        },
        zip_archiver: MockZipArchiver::default(),
        payload,
        should_be_compressed: true,
        request_compression: true,
        checksums: None,
    }
}

// IronVNC should detect that compressing the data is not effective and sending as is way more efficient.
fn upload_already_compressed_file_as_is() -> FileUploadTestCase {
    let mut payload = WriteBuf::new();
    payload.write_slice(&random_data(BIG_FILE_SIZE));

    FileUploadTestCase {
        fs_provider: InMemoryFileSystemProvider {
            storage: InMemoryStorage::new(payload.clone()),
        },
        zip_archiver: MockZipArchiver::default(),
        payload,
        should_be_compressed: false,
        request_compression: true,
        checksums: None,
    }
}

fn upload_with_delta_file_transfer() -> FileUploadTestCase {
    let mut payload = WriteBuf::new();
    payload.write_slice(&random_data(BIG_FILE_SIZE));

    let checksums = vec![
        ultra_file_transfer_chunk_checksum(&payload.filled()[..ULTRA_FT_BLOCK_SIZE]),
        ultra_file_transfer_chunk_checksum(&payload.filled()[ULTRA_FT_BLOCK_SIZE..][..ULTRA_FT_BLOCK_SIZE]),
    ];

    FileUploadTestCase {
        fs_provider: InMemoryFileSystemProvider {
            storage: InMemoryStorage::new(payload.clone()),
        },
        zip_archiver: MockZipArchiver::default(),
        payload,
        should_be_compressed: false,
        request_compression: false,
        checksums: Some(FileChecksums(Cow::Owned(checksums))),
    }
}

fn file_upload_fully_if_checksums_are_wrong() -> FileUploadTestCase {
    let mut payload = WriteBuf::new();
    payload.write_slice(&random_data(BIG_FILE_SIZE));

    let checksums = vec![rand::random::<u32>(), rand::random::<u32>()];

    FileUploadTestCase {
        fs_provider: InMemoryFileSystemProvider {
            storage: InMemoryStorage::new(payload.clone()),
        },
        zip_archiver: MockZipArchiver::default(),
        payload,
        should_be_compressed: false,
        request_compression: false,
        checksums: Some(FileChecksums(Cow::Owned(checksums))),
    }
}

#[rstest]
#[timeout(std::time::Duration::from_millis(100))]
#[case::upload_empty_file(upload_empty_file())]
#[case::upload_small_file(upload_small_file())]
#[case::upload_big_file(upload_big_file())]
#[case::upload_compressed_file(upload_compressed_file())]
#[case::upload_already_compressed_file_as_is(upload_already_compressed_file_as_is())]
#[case::upload_with_delta_file_transfer(upload_with_delta_file_transfer())]
#[case::file_upload_fully_if_checksums_are_wrong(file_upload_fully_if_checksums_are_wrong())]
fn file_upload(#[case] case: FileUploadTestCase) {
    let FileUploadTestCase {
        fs_provider,
        zip_archiver,
        payload,
        should_be_compressed,
        request_compression,
        checksums,
    } = case;

    let (mut session, mut ready_to_process) = session_bootstrap(fs_provider, zip_archiver.clone());
    let mut session_events;
    let mut out = WriteBuf::new();

    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");
    let dst_path = r"C:\Users\user\Desktop\";

    let payload_size = payload.filled_len();

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            compression: request_compression,
            zip_archiver: Box::new(zip_archiver),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let full_dst_path = VncStr::from_bytes(format!("{dst_path}{file_name}").as_bytes().to_vec());
    {
        let expected_message = UltraFileTransfer::FileTransferOffer(FileHeader {
            path: full_dst_path.clone(),
            status: FileStatus::Opened {
                size: payload_size as u64,
                timestamp: Some(SystemTime {
                    year: 1970,
                    month: 1,
                    day: 1,
                    hour: 0,
                    minute: 0,
                }),
            },
        });
        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    {
        (ready_to_process, session_events) = session_input_message(
            &mut session,
            UltraFileTransfer::FileAcceptHeader(FileAcceptHeader {
                path: full_dst_path,
                status: FileAcceptHeaderStatus::Successful,
            }),
            ready_to_process,
            &mut out,
        )
        .unwrap();

        let expected = SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: file_name.to_string(),
            size: payload_size,
            kind: FileTransferKind::Upload,
        });

        assert_eq!(expected, session_events[0]);
    }

    if let Some(checksums) = checksums {
        (ready_to_process, _) = session_input_message(
            &mut session,
            UltraFileTransfer::FileChecksums(checksums),
            ready_to_process,
            &mut out,
        )
        .unwrap()
    }

    ready_to_process =
        verify_file_packets(payload.filled(), &mut session, should_be_compressed, ready_to_process).unwrap();

    {
        (_, session_events) = session_perform_action(
            &mut session,
            FileTransferSendNextChunkAction,
            ready_to_process,
            &mut out,
        )
        .unwrap();

        file_transfer_assert_encoded_expected_message(UltraFileTransfer::Eof, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
            session_events[0],
        );
    }
}

#[test]
fn directory_upload() {
    let FileUploadTestCase {
        fs_provider,
        zip_archiver,
        payload,
        should_be_compressed,
        request_compression,
        checksums,
    } = FileUploadTestCase::default();

    let (mut session, mut ready_to_process) = session_bootstrap(fs_provider, zip_archiver.clone());
    let mut session_events;
    let mut out = WriteBuf::new();

    let file_name = "testdir";
    let path = format!("{HOST_PATH}{file_name}");
    let dst_path = r"C:\Users\user\Desktop\";
    let ultra_file_name = "!UVNCDIR-testdir.zip";

    let payload_size = payload.filled_len();

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            compression: request_compression,
            zip_archiver: Box::<MockZipArchiver>::new(MockZipArchiver::new(payload.to_owned())),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let full_dst_path = VncStr::from_bytes(format!("{dst_path}{ultra_file_name}").as_bytes().to_vec());
    {
        let expected_message = UltraFileTransfer::FileTransferOffer(FileHeader {
            path: full_dst_path.clone(),
            status: FileStatus::Opened {
                size: payload_size as u64,
                timestamp: Some(SystemTime {
                    year: 1970,
                    month: 1,
                    day: 1,
                    hour: 0,
                    minute: 0,
                }),
            },
        });
        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    {
        (ready_to_process, session_events) = session_input_message(
            &mut session,
            UltraFileTransfer::FileAcceptHeader(FileAcceptHeader {
                path: full_dst_path,
                status: FileAcceptHeaderStatus::Successful,
            }),
            ready_to_process,
            &mut out,
        )
        .unwrap();

        let expected = SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: ultra_file_name.to_string(),
            size: payload_size,
            kind: FileTransferKind::Upload,
        });

        assert_eq!(expected, session_events[0]);
    }

    if let Some(checksums) = checksums {
        (ready_to_process, _) = session_input_message(
            &mut session,
            UltraFileTransfer::FileChecksums(checksums),
            ready_to_process,
            &mut out,
        )
        .unwrap()
    }

    ready_to_process =
        verify_file_packets(payload.filled(), &mut session, should_be_compressed, ready_to_process).unwrap();

    {
        (_, session_events) = session_perform_action(
            &mut session,
            FileTransferSendNextChunkAction,
            ready_to_process,
            &mut out,
        )
        .unwrap();

        file_transfer_assert_encoded_expected_message(UltraFileTransfer::Eof, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
            session_events[0],
        );
    }
}

fn verify_file_packets(
    mut expected: &[u8],
    session: &mut Session,
    should_be_compressed: bool,
    mut ready_to_process: ReadyToProcess,
) -> SessionResult<ReadyToProcess> {
    let mut session_events;
    let mut out = WriteBuf::new();

    while !expected.is_empty() {
        (ready_to_process, session_events) =
            session_perform_action(session, FileTransferSendNextChunkAction, ready_to_process, &mut out)?;

        let decoded = UltraFileTransfer::decode(out.filled())?;
        match &decoded {
            UltraFileTransfer::FilePacket(packet) => {
                let next_start = match packet {
                    FilePacket::Plain(plain) => {
                        assert!(!should_be_compressed);

                        assert_eq!(&expected[..plain.len()], plain.as_bytes());
                        plain.len()
                    }
                    FilePacket::Compressed(compressed) => {
                        assert!(should_be_compressed);

                        let mut decompressor = Decompressor::new(DecompressionConfig::default().with_header());
                        let mut zlib_buffer = WriteBuf::new();
                        decompressor.decompress(compressed.as_bytes(), &mut zlib_buffer)?;

                        assert_eq!(&expected[..zlib_buffer.filled_len()], zlib_buffer.filled());
                        zlib_buffer.filled_len()
                    }
                    FilePacket::Delta(compressed) => {
                        assert!(!should_be_compressed);
                        *compressed as usize
                    }
                };
                expected = &expected[next_start..];

                assert_eq!(
                    SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk { size: packet.size()? }),
                    session_events[0]
                );
            }
            _ => panic!("Expect only UltraFileTransfer::FilePacket"),
        }

        out.clear();
    }

    Ok(ready_to_process)
}

#[test]
fn transfer_ends_after_abort_action() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(InMemoryFileSystemProvider::default(), MockZipArchiver::default());
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\Desktop\test";
    let compression = false;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            compression,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = UltraFileTransfer::FileTransferRequest(FileTransferRequest {
            compression,
            path: VncStr::from_slice(path.as_bytes()),
        });

        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = UltraFileTransfer::FileHeader(FileHeader {
        path: VncStr::from_slice(path.as_bytes()),
        status: FileStatus::Opened {
            size: 0,
            timestamp: None,
        },
    });

    (ready_to_process, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();
    out.clear();
    {
        let expected = SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: "test".to_string(),
            size: 0,
            kind: FileTransferKind::Download,
        });

        assert_eq!(expected, session_events[0]);
    }

    (_, session_events) =
        session_perform_action(&mut session, FileTransferAbortAction, ready_to_process, &mut out).unwrap();

    {
        let expected_message = UltraFileTransfer::Abort(Abort {
            permission: 0,
            version: UltraFileTransferVersion::V3,
        });
        file_transfer_assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
            session_events[0],
        );
    }

    let ctx = session.ctx.extensions.get::<UltraFileTransferCtx>().unwrap();
    assert!(!ctx.is_session_running());
}

#[test]
fn transfer_ends_after_server_sent_abort() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(InMemoryFileSystemProvider::default(), MockZipArchiver::default());
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\Desktop\test";
    let compression = false;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            compression,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = UltraFileTransfer::FileTransferRequest(FileTransferRequest {
            compression,
            path: VncStr::from_slice(path.as_bytes()),
        });

        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = UltraFileTransfer::FileHeader(FileHeader {
        path: VncStr::from_slice(path.as_bytes()),
        status: FileStatus::Opened {
            size: 0,
            timestamp: None,
        },
    });

    (ready_to_process, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();
    out.clear();
    {
        let expected = SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: "test".to_string(),
            size: 0,
            kind: FileTransferKind::Download,
        });

        assert_eq!(expected, session_events[0]);
    }

    let msg = UltraFileTransfer::Abort(Abort {
        permission: 0,
        version: UltraFileTransferVersion::V3,
    });
    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let ctx = session.ctx.extensions.get::<UltraFileTransferCtx>().unwrap();
    assert!(!ctx.is_session_running());
}

#[test]
fn download_ends_if_server_failed_to_open_the_file() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(InMemoryFileSystemProvider::default(), MockZipArchiver::default());
    let session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\Desktop\test";
    let compression = false;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            compression,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = UltraFileTransfer::FileTransferRequest(FileTransferRequest {
            compression,
            path: VncStr::from_slice(path.as_bytes()),
        });

        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = UltraFileTransfer::FileHeader(FileHeader {
        path: VncStr::from_slice(path.as_bytes()),
        status: FileStatus::Failed,
    });

    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();
    {
        assert!(matches!(
            session_events[0],
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
        ));
    }

    let ctx = session.ctx.extensions.get::<UltraFileTransferCtx>().unwrap();
    assert!(!ctx.is_session_running());
}

#[test]
fn transfer_ends_if_client_fails_to_create_the_file() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(InMemoryFileSystemProvider::default(), MockZipArchiver::default());
    let session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\Desktop\test";
    let compression = false;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            compression,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = UltraFileTransfer::FileTransferRequest(FileTransferRequest {
            compression,
            path: VncStr::from_slice(path.as_bytes()),
        });

        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = UltraFileTransfer::FileHeader(FileHeader {
        path: VncStr::from_slice(r"".as_bytes()),
        status: FileStatus::Opened {
            size: 0,
            timestamp: None,
        },
    });

    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();
    {
        let expected_message = UltraFileTransferHeaderResponse::reject().encode_vec().unwrap();
        assert_eq!(&expected_message, &out.filled()[0..expected_message.len()]);

        assert!(matches!(
            session_events[0],
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
        ));
    }

    let ctx = session.ctx.extensions.get::<UltraFileTransferCtx>().unwrap();
    assert!(!ctx.is_session_running());
}

#[test]
fn upload_ends_if_server_failed_to_create_the_file() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(InMemoryFileSystemProvider::default(), MockZipArchiver::default());
    let session_events;
    let mut out = WriteBuf::new();

    let dst_path = r"C:\Users\user\Desktop\";
    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            compression: false,
            zip_archiver: Box::<MockZipArchiver>::default(),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let full_dst_path = VncStr::from_bytes(format!("{dst_path}{file_name}").as_bytes().to_vec());
    {
        let expected_message = UltraFileTransfer::FileTransferOffer(FileHeader {
            path: full_dst_path.clone(),
            status: FileStatus::Opened {
                size: 0u64,
                timestamp: Some(SystemTime {
                    year: 1970,
                    month: 1,
                    day: 1,
                    hour: 0,
                    minute: 0,
                }),
            },
        });
        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    {
        (_, session_events) = session_input_message(
            &mut session,
            UltraFileTransfer::FileAcceptHeader(FileAcceptHeader {
                path: VncStr::new(),
                status: FileAcceptHeaderStatus::Failed,
            }),
            ready_to_process,
            &mut out,
        )
        .unwrap();

        assert!(matches!(
            session_events[0],
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
        ));
    }

    let ctx = session.ctx.extensions.get::<UltraFileTransferCtx>().unwrap();
    assert!(!ctx.is_session_running());
}

#[test]
fn upload_ends_if_client_fails_to_open_the_file() {
    #[derive(Debug, Copy, Clone)]
    struct FailingFileSystemAPIProvider;

    impl FileSystemProvider for FailingFileSystemAPIProvider {
        fn create_storage(&self, file_name: &str) -> anyhow::Result<FileTransferStorage> {
            bail!("Failed to create {file_name}");
        }

        fn open_storage(&self, path: &str) -> anyhow::Result<FileTransferStorage> {
            bail!("Failed to open {path}");
        }

        fn remove_storage(&self, storage: &mut FileTransferStorage) -> SessionResult<()> {
            bail!("Failed to remove {:?}", storage.path());
        }

        fn create_directory(&self, name: &str) -> SessionResult<Box<dyn Container>> {
            bail!("Failed to create {name}");
        }

        fn open_directory(&self, path: &str) -> SessionResult<Box<dyn Container>> {
            bail!("Failed to open {path}");
        }

        fn is_directory(&self, path: &str) -> bool {
            path.ends_with("dir")
        }

        fn join(&self, parent: &str, path: &str) -> SessionResult<String> {
            bail!("Failed to join {parent} with {path}");
        }

        fn file_name<'a>(&self, _path: &'a str) -> Option<&'a str> {
            None
        }

        fn boxed_clone(&self) -> Box<dyn FileSystemProvider> {
            Box::new(FailingFileSystemAPIProvider)
        }
    }

    let (mut session, ready_to_process) = session_bootstrap(FailingFileSystemAPIProvider, MockZipArchiver::default());
    let session_events;
    let mut out = WriteBuf::new();

    let dst_path = r"C:\Users\user\Desktop\";
    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");

    (_, session_events) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            compression: false,
            zip_archiver: Box::<MockZipArchiver>::default(),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let ctx = session.ctx.extensions.get::<UltraFileTransferCtx>().unwrap();
    assert!(!ctx.is_session_running());
}

#[test]
fn upload_aborts_if_client_fails_to_zip_directory() {
    let (mut session, ready_to_process) = session_bootstrap(InMemoryFileSystemProvider::default(), FailingZipArchiver);
    let session_events;
    let mut out = WriteBuf::new();

    let dst_path = r"C:\Users\user\Desktop\";
    let file_name = "testdir";
    let path = format!("{HOST_PATH}{file_name}");

    (_, session_events) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            compression: false,
            zip_archiver: Box::<FailingZipArchiver>::default(),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    file_transfer_assert_encoded_expected_message(
        UltraFileTransfer::Abort(Abort {
            permission: 0,
            version: UltraFileTransferVersion::V3,
        }),
        &mut out,
    );

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let ctx = session.ctx.extensions.get::<UltraFileTransferCtx>().unwrap();
    assert!(!ctx.is_session_running());
}

#[test]
fn download_ends_if_client_fails_to_unzip_directory() {
    let FileDownloadTestCase {
        fs_provider,
        file_packets,
        payload_size,
        expected_payload,
        checksums,
        ..
    } = FileDownloadTestCase::default();

    let (mut session, mut ready_to_process) = session_bootstrap(fs_provider, FailingZipArchiver);
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\Desktop\test";
    let request_path = r"C:\Users\user\Desktop\[ test ]";
    let zipped_path = r"C:\Users\user\Desktop\!UVNCDIR-test.zip";
    let compression = false;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        DirectoryDownloadAction {
            path: WinPathBuf::from(path),
            compression,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = UltraFileTransfer::FileTransferRequest(FileTransferRequest {
            compression,
            path: VncStr::from_slice(request_path.as_bytes()),
        });

        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = UltraFileTransfer::FileHeader(FileHeader {
        path: VncStr::from_slice(zipped_path.as_bytes()),
        status: FileStatus::Opened {
            size: payload_size.try_into().unwrap(),
            timestamp: Some(SystemTime {
                year: 2024,
                month: 4,
                day: 2,
                hour: 10,
                minute: 42,
            }),
        },
    });

    (ready_to_process, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        if let Some(checksums) = checksums {
            file_transfer_assert_encoded_expected_message(UltraFileTransfer::FileChecksums(checksums), &mut out);
        }

        let expected_message = UltraFileTransferHeaderResponse::accept(payload_size.try_into().unwrap())
            .unwrap()
            .encode_vec()
            .unwrap();
        assert_eq!(out.filled(), expected_message);
        out.clear();

        let expected_event = SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: "!UVNCDIR-test.zip".to_string(),
            size: payload_size,
            kind: FileTransferKind::Download,
        });

        assert_eq!(expected_event, session_events[0],);
    }

    ready_to_process = input_file_packets(&file_packets, &mut session, ready_to_process).unwrap();

    verify_written_data(&session, &expected_payload);

    {
        (_, session_events) =
            session_input_message(&mut session, UltraFileTransfer::Eof, ready_to_process, &mut out).unwrap();
        assert!(matches!(
            session_events[0],
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
        ));
    }
}

fn start_session_with_not_available_file_transfer() -> (Session, ReadyToProcess) {
    let (mut session, must_poll) = Session::builder(ServerInit {
        framebuffer_width: 1,
        framebuffer_height: 1,
        pixel_format: PixelFormat::BPP32_COMMON,
        name: "".into(),
    })
    .with_preset(UltraPreset)
    .build();

    let mut ready_to_process = session.poll_end(must_poll);
    let session_events;

    let mut out = WriteBuf::new();

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileTransferSessionOpenAction {
            fs_provider: Box::<InMemoryFileSystemProvider>::default(),
            zip_archiver: Box::<MockZipArchiver>::default(),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    file_transfer_assert_encoded_expected_message(
        UltraFileTransfer::Abort(Abort {
            permission: 0,
            version: UltraFileTransferVersion::V3,
        }),
        &mut out,
    );

    (ready_to_process, session_events) = session_input_message(
        &mut session,
        UltraFileTransfer::FileTransferAccess(FileTransferAccess { allowed: false }),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_eq!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::NotAvailable)
    );

    (session, ready_to_process)
}

#[test]
fn cannot_start_file_download_if_not_available() {
    let (mut session, ready_to_process) = start_session_with_not_available_file_transfer();

    let mut out = WriteBuf::new();
    let file_name = "test.txt";
    let path = format!("{HOST_PATH}{file_name}");

    let err = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            compression: false,
        },
        ready_to_process,
        &mut out,
    )
    .err()
    .unwrap();

    assert_eq!(&err.to_string(), "can't download a file since session is not opened")
}

#[test]
fn cannot_start_file_upload_if_not_available() {
    let (mut session, ready_to_process) = start_session_with_not_available_file_transfer();

    let mut out = WriteBuf::new();
    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");

    let err = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path.clone()),
            dst_path: WinPathBuf::from(r"D:\test"),
            compression: false,
            zip_archiver: Box::<MockZipArchiver>::default(),
        },
        ready_to_process,
        &mut out,
    )
    .err()
    .unwrap();

    let res = format!("can't upload `{path}` since session is not opened");
    assert_eq!(&err.to_string(), &res);
}

#[test]
fn session_end_stop_file_transfer() {
    let FileDownloadTestCase {
        fs_provider,
        zip_archiver,
        file_packets,
        payload_size,
        expected_payload,
        checksums,
    } = download_plain_small_file();

    let (mut session, mut ready_to_process) = session_bootstrap(fs_provider, zip_archiver);
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\Desktop\test";
    let compression = false;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            compression,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = UltraFileTransfer::FileTransferRequest(FileTransferRequest {
            compression,
            path: VncStr::from_slice(path.as_bytes()),
        });

        file_transfer_assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = UltraFileTransfer::FileHeader(FileHeader {
        path: VncStr::from_slice(path.as_bytes()),
        status: FileStatus::Opened {
            size: payload_size.try_into().unwrap(),
            timestamp: None,
        },
    });

    (ready_to_process, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        if let Some(checksums) = checksums {
            file_transfer_assert_encoded_expected_message(UltraFileTransfer::FileChecksums(checksums), &mut out);
        }

        let expected_message = UltraFileTransferHeaderResponse::accept(payload_size.try_into().unwrap())
            .unwrap()
            .encode_vec()
            .unwrap();
        assert_eq!(out.filled(), expected_message);
        out.clear();

        let expected_event = SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: "test".to_string(),
            size: payload_size,
            kind: FileTransferKind::Download,
        });

        assert_eq!(expected_event, session_events[0],);
    }

    ready_to_process = input_file_packets(&file_packets, &mut session, ready_to_process).unwrap();

    verify_written_data(&session, &expected_payload);

    (_, session_events) =
        session_perform_action(&mut session, FileTransferSessionEndAction, ready_to_process, &mut out).unwrap();

    file_transfer_assert_encoded_expected_message(SessionEnd, &mut out);

    assert_eq!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished)
    );
    assert_eq!(
        session_events[1],
        SessionEvent::FileTransfer(FileTransferEvent::SessionEnded)
    );
}
