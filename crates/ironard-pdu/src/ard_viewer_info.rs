use ironvnc_core::{
    cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
    impl_pdu_pod, BodyFindLength, DecodeBody, EncodeBody, Error, ErrorContext, Hint, IntoOwned, Padding, ReadCursor,
    StaticHint, StaticName, TypeTag, VncSlice, WriteCursor,
};

pub const ARD_STATE_CHANGE_SERVER_PASTEBOARD_UPDATED: u16 = 2;
pub const ARD_MSG_STATE_CHANGE_ID: u8 = 20;

#[derive(Debug, Clone, Copy)]
pub enum ArdCommandSupportHint {
    ViewerInfo,
    StateChange,
}

impl Hint for ArdCommandSupportHint {
    fn as_str(&self) -> &'static str {
        match &self {
            ArdCommandSupportHint::ViewerInfo => "ArdViewerInfo",
            ArdCommandSupportHint::StateChange => "ArdStateChange",
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdViewerInfo {
    pub version: u16,
    pub viewer_app_id: u32,
    pub viewer_app_major_version: u32,
    pub viewer_app_minor_version: u32,
    pub viewer_app_patch_version: u32,
    pub osx_major_version: u32,
    pub osx_minor_version: u32,
    pub osx_patch_version: u32,
    pub viewer_command: [u8; 32],
}

impl_pdu_pod!(ArdViewerInfo);

impl StaticHint for ArdViewerInfo {
    const HINT: &'static dyn Hint = &ArdCommandSupportHint::ViewerInfo;
}

impl TypeTag for ArdViewerInfo {
    const MESSAGE_TYPE: u8 = 33;
}

impl BodyFindLength for ArdViewerInfo {
    const BODY_FIXED_PART_SIZE: usize =  1 /* padding */ + 2 /* size */ + 2 /* version */
        + 4 /* viewer app id */ + 4 /* viewer app major version */ + 4 /* viewer app minor version */
        + 4 /* viewer app patch version */ + 4 /* osx major version */ + 4 /* osx minor version */
        + 4 /* osx patch version */ + 32 /* viewer commands */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> DecodeBody<'de> for ArdViewerInfo {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let _size = src.read_u16();
        let version = src.read_u16();
        let viewer_app_id = src.read_u32();
        let viewer_app_major_version = src.read_u32();
        let viewer_app_minor_version = src.read_u32();
        let viewer_app_patch_version = src.read_u32();
        let osx_major_version = src.read_u32();
        let osx_minor_version = src.read_u32();
        let osx_patch_version = src.read_u32();

        Ok(Self {
            version,
            viewer_app_id,
            viewer_app_major_version,
            viewer_app_minor_version,
            viewer_app_patch_version,
            osx_major_version,
            osx_minor_version,
            osx_patch_version,
            viewer_command: src.read_array::<32>(),
        })
    }
}

impl EncodeBody for ArdViewerInfo {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(cast_length!(
            Self::BODY_FIXED_PART_SIZE - 1 /* padding */ - 2, /* size */
            "ArdViewerInfo encode",
            "size"
        )?);
        dst.write_u16(self.version);
        dst.write_u32(self.viewer_app_id);
        dst.write_u32(self.viewer_app_major_version);
        dst.write_u32(self.viewer_app_minor_version);
        dst.write_u32(self.viewer_app_patch_version);
        dst.write_u32(self.osx_major_version);
        dst.write_u32(self.osx_minor_version);
        dst.write_u32(self.osx_patch_version);
        dst.write_array(&self.viewer_command);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl ArdViewerInfo {
    pub fn set_viewer_command_support(mut self, cmd: u8, support: bool) -> Result<Self, Error> {
        let comand_bit_idx: u8 = cmd & 7;
        let command_byte_idx = usize::from(cmd / 7);

        let bitmask = 1 << (7 - comand_bit_idx);
        match (support, self.viewer_command.get_mut(command_byte_idx)) {
            (true, Some(elem)) => *elem |= bitmask,
            (false, Some(elem)) => *elem &= !(bitmask),
            _ => {
                return Err(Error::Other {
                    context: ErrorContext::new("no element at given index"),
                })
            }
        };

        Ok(self)
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdStateChange<'a> {
    pub flags: u16,
    pub message_type: u16,
    pub data: VncSlice<'a>,
}

impl_pdu_borrowing!(ArdStateChange, OwnedArdStateChange);

impl StaticHint for ArdStateChange<'_> {
    const HINT: &'static dyn Hint = &ArdCommandSupportHint::StateChange;
}

impl TypeTag for ArdStateChange<'_> {
    const MESSAGE_TYPE: u8 = 20;
}

impl BodyFindLength for ArdStateChange<'_> {
    const BODY_FIXED_PART_SIZE: usize =  1 /* padding */ + 2 /* size */ + 2 /* flags */ + 2 /* type */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        Padding::<1>::read(&mut src);

        let size: usize = cast_length!(src.read_u16(), "size")?;
        if size < 4 {
            return Err(Error::InvalidMessage {
                name: ArdStateChange::NAME,
                field: "size",
                reason: "size is less than 4 bytes",
            });
        }

        // The size includes the size of flags and a message type(4 bytes) as well as the payload size after the fields.
        // Payload actually present when size is more than 4 bytes.
        if size == 4 {
            return Ok(Some(Self::BODY_FIXED_PART_SIZE));
        }

        Ok(Some(Self::BODY_FIXED_PART_SIZE + size - 4))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for ArdStateChange<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let size: usize = cast_length!(src.read_u16(), "size")?;
        if size < 4 {
            return Err(Error::InvalidMessage {
                name: ArdStateChange::NAME,
                field: "size",
                reason: "size is less than 4 bytes",
            });
        }

        let flags = src.read_u16();
        let message_type = src.read_u16();

        let data = if size > 4 {
            ensure_size!(in: src, size: size - 4);
            VncSlice::from_slice(src.read_slice(size - 4))
        } else {
            VncSlice::default()
        };

        Ok(Self {
            flags,
            message_type,
            data,
        })
    }
}

impl EncodeBody for ArdStateChange<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(cast_length!(self.data.len() + 4, "data size")?);
        dst.write_u16(self.flags);
        dst.write_u16(self.message_type);
        dst.write_slice(self.data.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE + self.data.len()
    }
}

impl IntoOwned for ArdStateChange<'_> {
    type Owned = OwnedArdStateChange;

    fn into_owned(self) -> Self::Owned {
        OwnedArdStateChange {
            flags: self.flags,
            message_type: self.message_type,
            data: self.data.into_owned(),
        }
    }
}
