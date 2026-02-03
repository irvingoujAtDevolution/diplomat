use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, VncStr, WriteCursor,
    check_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::file_transfer::ContentParam;
use crate::file_transfer::sub_header::UltraFileTransferSubHeader;

pub const RENAME_COMMAND_PATHS_SEPARATOR: u8 = b'*';

#[derive(Debug)]
pub(super) enum CommandHint {
    Request,
    Response,
}

impl Hint for CommandHint {
    fn as_str(&self) -> &'static str {
        match &self {
            CommandHint::Request => "Request",
            CommandHint::Response => "Response",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum CommandType<'a> {
    CreateDirectory,
    DeleteFile,
    Rename { new_path: VncStr<'a> },
}

impl IntoOwned for CommandType<'_> {
    type Owned = CommandType<'static>;

    fn into_owned(self) -> Self::Owned {
        match self {
            CommandType::CreateDirectory => CommandType::CreateDirectory,
            CommandType::DeleteFile => CommandType::DeleteFile,
            CommandType::Rename { new_path } => CommandType::Rename {
                new_path: new_path.into_owned(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandRequest<'a> {
    ty: CommandType<'a>,
    item: VncStr<'a>,
}

impl<'a> CommandRequest<'a> {
    /// # Errors
    ///
    /// Returns an error if `ty` is `CommandType::Rename { new_path }`
    /// and either `item` or `new_path` contains the `*` character.
    pub fn new(ty: CommandType<'a>, item: VncStr<'a>) -> Result<Self, Error> {
        validate_rename_command(&ty, &item, Self::NAME)?;

        Ok(Self { ty, item })
    }
}

impl StaticHint for CommandRequest<'_> {
    const HINT: &'static dyn Hint = &CommandHint::Request;
}

impl_pdu_borrowing!(CommandRequest, OwnedCommandRequest);

impl FindLength for CommandRequest<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let Some(length) = UltraFileTransferSubHeader::find_frame_length(bytes)? else {
            return Ok(None);
        };

        Ok(Some(length))
    }
}

impl<'a, 'de: 'a> Decode<'de> for CommandRequest<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_size!(in: src, size: UltraFileTransferSubHeader::FIXED_PART_SIZE);

        let UltraFileTransferSubHeader {
            content_param, length, ..
        } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);

        let mut item = src.read_slice(length);

        let ty = match content_param {
            ContentParam::DIRECTORY_CREATE_REQUEST => CommandType::CreateDirectory,
            ContentParam::FILE_DELETE_REQUEST => CommandType::DeleteFile,
            ContentParam::FILE_RENAME_REQUEST | ContentParam::DIRECTORY_RENAME_REQUEST => {
                let new_path;
                (item, new_path) = decode_rename_command_paths(item, Self::NAME)?;
                CommandType::Rename {
                    new_path: VncStr::from_slice(new_path),
                }
            }
            _ => {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "content param",
                    reason: "unknown command type",
                });
            }
        };

        Ok(Self {
            ty,
            item: VncStr::from_slice(item),
        })
    }
}

impl Encode for CommandRequest<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let content_param = match self.ty {
            CommandType::CreateDirectory => ContentParam::DIRECTORY_CREATE_REQUEST,
            CommandType::DeleteFile => ContentParam::FILE_DELETE_REQUEST,
            CommandType::Rename { .. } => ContentParam::FILE_RENAME_REQUEST,
        };

        UltraFileTransferSubHeader {
            content_param,
            size: 0,
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "self.frame_length() >= UltraFileTransferSubHeader::FIXED_PART_SIZE, so no underflow can occur"
            )]
            length: self.frame_length() - UltraFileTransferSubHeader::FIXED_PART_SIZE,
        }
        .encode_cursor(dst)?;

        dst.write_slice(self.item.as_bytes());
        if let CommandType::Rename { ref new_path } = self.ty {
            dst.write_u8(RENAME_COMMAND_PATHS_SEPARATOR);
            dst.write_slice(new_path.as_bytes());
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let new_path_length = if let CommandType::Rename { ref new_path } = self.ty {
            new_path
                .len()
                .saturating_add(size_of_val(&RENAME_COMMAND_PATHS_SEPARATOR))
        } else {
            0
        };

        let frame_length = UltraFileTransferSubHeader::FIXED_PART_SIZE
            .saturating_add(self.item.len())
            .saturating_add(new_path_length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for CommandRequest<'_> {
    type Owned = OwnedCommandRequest;

    fn into_owned(self) -> Self::Owned {
        OwnedCommandRequest {
            ty: self.ty.into_owned(),
            item: self.item.into_owned(),
        }
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for CommandRequest<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        CommandRequest::new(u.arbitrary()?, u.arbitrary()?).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum CommandResponseStatus {
    Succeed,
    Failed,
}

impl TryFrom<u32> for CommandResponseStatus {
    type Error = Error;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(CommandResponseStatus::Succeed),
            u32::MAX => Ok(CommandResponseStatus::Failed),
            _ => Err(Error::InvalidMessage {
                name: CommandResponse::NAME,
                field: "status",
                reason: "unknown status value",
            }),
        }
    }
}

impl From<CommandResponseStatus> for u32 {
    fn from(value: CommandResponseStatus) -> Self {
        match value {
            CommandResponseStatus::Succeed => 0,
            CommandResponseStatus::Failed => u32::MAX,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandResponse<'a> {
    ty: CommandType<'a>,
    item: VncStr<'a>,
    status: CommandResponseStatus,
}

impl<'a> CommandResponse<'a> {
    /// # Errors
    ///
    /// Returns an error if `ty` is `CommandType::Rename { new_path }`
    /// and either `item` or `new_path` contains the `*` character.
    pub fn new(ty: CommandType<'a>, item: VncStr<'a>, status: CommandResponseStatus) -> Result<Self, Error> {
        validate_rename_command(&ty, &item, Self::NAME)?;

        Ok(Self { ty, item, status })
    }

    pub fn command_type(&self) -> &CommandType<'_> {
        &self.ty
    }

    pub fn item(&self) -> &VncStr<'a> {
        &self.item
    }

    pub fn status(&self) -> CommandResponseStatus {
        self.status
    }
}

impl StaticHint for CommandResponse<'_> {
    const HINT: &'static dyn Hint = &CommandHint::Response;
}

impl_pdu_borrowing!(CommandResponse, OwnedCommandResponse);

impl FindLength for CommandResponse<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let Some(length) = UltraFileTransferSubHeader::find_frame_length(bytes)? else {
            return Ok(None);
        };

        Ok(Some(length))
    }
}

impl<'a, 'de: 'a> Decode<'de> for CommandResponse<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_size!(in: src, size: UltraFileTransferSubHeader::FIXED_PART_SIZE);

        let UltraFileTransferSubHeader {
            content_param,
            length,
            size,
        } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);

        let mut item = src.read_slice(length);

        let ty = match content_param {
            ContentParam::DIRECTORY_CREATE_RESPONSE => CommandType::CreateDirectory,
            ContentParam::FILE_DELETE_RESPONSE => CommandType::DeleteFile,
            ContentParam::FILE_RENAME_RESPONSE | ContentParam::DIRECTORY_RENAME_RESPONSE => {
                let new_path;
                (item, new_path) = decode_rename_command_paths(item, Self::NAME)?;
                CommandType::Rename {
                    new_path: VncStr::from_slice(new_path),
                }
            }
            _ => {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "content param",
                    reason: "unknown command type",
                });
            }
        };

        Ok(Self {
            ty,
            item: VncStr::from_slice(item),
            status: CommandResponseStatus::try_from(size)?,
        })
    }
}

impl Encode for CommandResponse<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let content_param = match self.ty {
            CommandType::CreateDirectory => ContentParam::DIRECTORY_CREATE_RESPONSE,
            CommandType::DeleteFile => ContentParam::FILE_DELETE_RESPONSE,
            CommandType::Rename { .. } => ContentParam::FILE_RENAME_RESPONSE,
        };

        UltraFileTransferSubHeader {
            content_param,
            size: self.status.into(),
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "self.frame_length() >= UltraFileTransferSubHeader::FIXED_PART_SIZE, so no underflow can occur"
            )]
            length: self.frame_length() - UltraFileTransferSubHeader::FIXED_PART_SIZE,
        }
        .encode_cursor(dst)?;

        dst.write_slice(self.item.as_bytes());
        if let CommandType::Rename { ref new_path } = self.ty {
            dst.write_u8(RENAME_COMMAND_PATHS_SEPARATOR);
            dst.write_slice(new_path.as_bytes());
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let new_path_length = if let CommandType::Rename { ref new_path } = self.ty {
            new_path
                .len()
                .saturating_add(size_of_val(&RENAME_COMMAND_PATHS_SEPARATOR))
        } else {
            0
        };

        let body_length = UltraFileTransferSubHeader::FIXED_PART_SIZE
            .saturating_add(self.item().len())
            .saturating_add(new_path_length);
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for CommandResponse<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        CommandResponse::new(u.arbitrary()?, u.arbitrary()?, u.arbitrary()?)
            .map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

/// `body` should follow the format `<current name>*<new name>', with only a single `*`.
/// When not adhering to this format, an error is returned.
fn decode_rename_command_paths<'a>(body: &'a [u8], name: &'static str) -> Result<(&'a [u8], &'a [u8]), Error> {
    let separator_pos = body
        .iter()
        .position(|byte| *byte == RENAME_COMMAND_PATHS_SEPARATOR)
        .ok_or(Error::InvalidMessage {
            name,
            field: "rename command",
            reason: "rename command doesn't contain the current and the new name separator",
        })?;

    let (current_path, new_path) = body.split_at(separator_pos);

    if new_path.is_empty() {
        return Err(Error::InvalidMessage {
            name,
            field: "rename command",
            reason: "new name is empty",
        });
    }

    let new_path = &new_path[1..];
    if new_path.contains(&RENAME_COMMAND_PATHS_SEPARATOR) {
        return Err(Error::InvalidMessage {
            name,
            field: "rename command",
            reason: "name contains more than one path separator",
        });
    }

    Ok((current_path, new_path))
}

/// If `ty` is `CommandType::Rename`, both `item` and `new_path` must not contain `*`, otherwise an error is returned.
fn validate_rename_command(ty: &CommandType<'_>, item: &VncStr<'_>, name: &'static str) -> Result<(), Error> {
    if let CommandType::Rename { new_path } = ty {
        if item.contains(&RENAME_COMMAND_PATHS_SEPARATOR) {
            return Err(Error::InvalidMessage {
                name,
                field: "current path",
                reason: "item contains the rename command current and new paths separator",
            });
        }

        if new_path.contains(&RENAME_COMMAND_PATHS_SEPARATOR) {
            return Err(Error::InvalidMessage {
                name,
                field: "new path",
                reason: "new path contains the rename command current and new paths separator",
            });
        }
    }

    Ok(())
}

impl IntoOwned for CommandResponse<'_> {
    type Owned = OwnedCommandResponse;

    fn into_owned(self) -> Self::Owned {
        OwnedCommandResponse {
            ty: self.ty.into_owned(),
            item: self.item.into_owned(),
            status: self.status,
        }
    }
}
