use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, ErrorContext, Hint, Padding, ReadCursor, StaticHint, TypeTag,
    WriteCursor, cast_length, ensure_body_fixed_part_size, ensure_size, impl_pdu_pod,
};

#[derive(Debug, Clone, Copy)]
pub struct ArdViewerInfoHint;

impl Hint for ArdViewerInfoHint {
    fn as_str(&self) -> &'static str {
        "ArdViewerInfo"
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
    const HINT: &'static dyn Hint = &ArdViewerInfoHint;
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
    /// # Errors
    ///
    /// Returns an error in case the command is invalid. Valid commands are in the range [0; 223].
    pub fn set_viewer_command_support(mut self, cmd: u8, support: bool) -> Result<Self, Error> {
        let command_bit_idx: u8 = cmd & 7;
        let command_byte_idx = usize::from(cmd / 7);

        #[expect(clippy::arithmetic_side_effects, reason = "`command_bit_idx` is never larger than 7")]
        let bitmask = 1 << (7 - command_bit_idx);
        match (support, self.viewer_command.get_mut(command_byte_idx)) {
            (true, Some(elem)) => *elem |= bitmask,
            (false, Some(elem)) => *elem &= !(bitmask),
            _ => {
                return Err(Error::Other {
                    context: ErrorContext::new("no element at given index"),
                });
            }
        };

        Ok(self)
    }
}
