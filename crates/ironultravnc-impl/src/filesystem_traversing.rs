use ironultravnc_pdu::file_transfer::{
    DirectoryContentRequest, DirectoryPacket, DirectoryParam, DriveType, Drives, FileData, LocationRequest,
    UltraFileTransfer,
};
use ironvnc_core::{cast_int, Encode, IntoOwned, VncStr, WriteBuf};
use ironvnc_file_transfer::WinPathBuf;
use ironvnc_session::{
    ContentType, FileTransferEvent, RemoteObject, RemoteObjectType, SessionAction, SessionCtx, SessionEvent,
    SessionResult,
};
use time::OffsetDateTime;

pub(crate) fn handle_directory_packet(packet: DirectoryPacket, ctx: &mut SessionCtx) -> SessionResult<()> {
    struct EnteredFolder {
        path: String,
        entries: Vec<FileData<'static>>,
    }

    match packet.directory_param {
        DirectoryParam::FileAttributes | DirectoryParam::DirectoryName => {
            match ctx.extensions.get_mut::<EnteredFolder>() {
                Some(entered_folder) => {
                    let file_data = FileData::decode(packet.data.as_bytes())?;
                    debug!(?file_data, "Received");
                    entered_folder.entries.push(file_data.into_owned());
                }
                None => {
                    let directory_name = VncStr::from_slice(packet.data.as_bytes());
                    debug!(?directory_name, "Received");
                    if directory_name.is_empty() {
                        ctx.event_queue
                            .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                                ContentType::ContentRequestError {
                                    error: anyhow::Error::msg("server couldn't examine the requested directory"),
                                },
                            )))
                    } else {
                        ctx.extensions.insert(EnteredFolder {
                            path: directory_name.to_string(),
                            entries: Vec::new(),
                        });
                    }
                }
            }
        }
        DirectoryParam::DrivesResponse => {
            let drives = Drives::decode(packet.data.as_bytes())?;
            debug!(?drives, "Received");

            let drives = drives
                .0
                .iter()
                .map(|drive| ironvnc_session::Drive {
                    letter: drive.letter,
                    drive_type: match drive.drive_type {
                        DriveType::Fixed => ironvnc_session::DriveType::Fixed,
                        DriveType::Removable => ironvnc_session::DriveType::Removable,
                        DriveType::CdRom => ironvnc_session::DriveType::CdRom,
                        DriveType::Remote => ironvnc_session::DriveType::Remote,
                    },
                })
                .collect();

            ctx.event_queue
                .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                    ContentType::DrivesContent(drives),
                )))
        }
        DirectoryParam::DirectoryEnd => {
            debug!("Received directory end");
            if let Some(entered_folder) = ctx.extensions.remove::<EnteredFolder>() {
                let mut entries = Vec::with_capacity(entered_folder.entries.len());
                for entry in entered_folder.entries.iter() {
                    let obj = RemoteObject {
                        ty: match entry.is_dir() {
                            true => RemoteObjectType::Directory,
                            false => RemoteObjectType::File,
                        },
                        creation_time: windows_to_unix_time(cast_int!(
                            entry.creation_time,
                            "creation_time",
                            "Windows to Unix time cast"
                        )?),
                        access_time: windows_to_unix_time(cast_int!(
                            entry.access_time,
                            "access_time",
                            "Windows to Unix time cast"
                        )?),
                        write_time: windows_to_unix_time(cast_int!(
                            entry.write_time,
                            "write_time",
                            "Windows to Unix time cast"
                        )?),
                        size: entry.size,
                        name: entry.name.to_string(),
                    };

                    entries.push(obj);
                }

                ctx.event_queue
                    .enqueue(SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(
                        ContentType::DirectoryContent {
                            path: entered_folder.path,
                            entries,
                        },
                    )))
            }

            fn windows_to_unix_time(file_time: i64) -> Option<OffsetDateTime> {
                // A Windows file time is a 64-bit value that represents the number of 100-nanosecond intervals
                // that have elapsed since 12:00 midnight, January 1, 1601 A.D. (C.E.) Coordinated Universal Time (UTC).
                // Windows uses a file time to record when an application creates, accesses, or writes to a file.
                //
                // Reference: https://learn.microsoft.com/en-us/dotnet/api/system.datetime.tofiletime?view=net-8.0
                const WINDOWS_TO_UNIX_EPOCH_SECONDS: i64 = 11_644_473_600;
                const HUNDRED_NANOSECONDS: i64 = 10_000_000;

                let seconds_since_windows_epoch = file_time / HUNDRED_NANOSECONDS;
                let unix_timestamp = seconds_since_windows_epoch - WINDOWS_TO_UNIX_EPOCH_SECONDS;

                if unix_timestamp < 0 {
                    return None;
                }

                OffsetDateTime::from_unix_timestamp(unix_timestamp).ok()
            }
        }
    }

    Ok(())
}

/// An action to request list of drives of the server.
#[derive(Debug, Clone)]
pub struct RequestDrivesAction;

impl SessionAction for RequestDrivesAction {}

pub(crate) fn on_request_drives_action(_: RequestDrivesAction, out: &mut WriteBuf) -> SessionResult<()> {
    UltraFileTransfer::DirectoryContentRequest(DirectoryContentRequest(LocationRequest::DrivesList)).encode_buf(out)?;

    Ok(())
}

/// An action to request list of files of the directory on the server.
#[derive(Debug, Clone)]
pub struct RequestDirectoryContentAction {
    /// Path to the directory.
    pub path: WinPathBuf,
}

impl SessionAction for RequestDirectoryContentAction {}

pub(crate) fn on_request_directory_content_action(
    RequestDirectoryContentAction { path }: RequestDirectoryContentAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    // Since UltraVNC use FindFirstFile with `*` wildcard to search for directory entries,
    // we have to be sure that the folder path contains `\` at the end.
    // UltraVNC reference: https://github.com/ultravnc/UltraVNC/blob/4724ff8cfd1004b4adebf0b8ac1a3d22271be1e4/winvnc/winvnc/vncclient.cpp#L4179-L4191
    // FindFirstFile documentation: https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-findfirstfilea
    let mut path = path.normalize().to_string();
    path.push('\\');

    UltraFileTransfer::DirectoryContentRequest(DirectoryContentRequest(LocationRequest::DirectoryContent(
        VncStr::from(path),
    )))
    .encode_buf(out)?;

    Ok(())
}
