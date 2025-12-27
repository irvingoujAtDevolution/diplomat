use core::any::Any;

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, PixelFormat, ReadCursor, StaticHint, StaticName as _, VncStr,
    WriteCursor, cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing,
};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;

#[derive(Debug)]
pub struct ArdServerInitHint;

impl Hint for ArdServerInitHint {
    fn as_str(&self) -> &'static str {
        "ArdServerInit"
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdServerInit<'a> {
    pub framebuffer_width: u16,
    pub framebuffer_height: u16,
    pub pixel_format: PixelFormat,
    pub reserved: u16,
    pub server_flags: u32,
    pub server_commands: [u8; 16],
    pub name: VncStr<'a>,
}

impl ArdServerInit<'_> {
    const ARD_SERVER_COMMANDS_SIZE: usize = 16;
    const ARD_SERVER_INIT_EXTRA_FIELDS_SIZE: usize =
        2 /* reserved */ + 4 /* server flags */ + Self::ARD_SERVER_COMMANDS_SIZE;
}

impl_pdu_borrowing!(ArdServerInit, OwnedArdServerInit);

impl IntoOwned for ArdServerInit<'_> {
    type Owned = OwnedArdServerInit;

    fn into_owned(self) -> Self::Owned {
        ArdServerInit {
            name: self.name.into_owned(),
            ..self
        }
    }
}

impl ServerInit for ArdServerInit<'_> {
    fn framebuffer_width(&self) -> u16 {
        self.framebuffer_width
    }

    fn framebuffer_height(&self) -> u16 {
        self.framebuffer_height
    }

    fn pixel_format(&self) -> PixelFormat {
        self.pixel_format
    }

    fn name(&self) -> &VncStr<'_> {
        &self.name
    }

    fn boxed_clone(&self) -> Box<dyn ServerInit> {
        Box::new(self.clone().into_owned())
    }

    fn into_any_owned(self: Box<Self>) -> Box<dyn Any> {
        Box::new(self.into_owned())
    }
}

impl StaticHint for ArdServerInit<'_> {
    const HINT: &'static dyn Hint = &ArdServerInitHint;
}

impl FindLength for ArdServerInit<'_> {
    const FIXED_PART_SIZE: usize = 2 /* width */ + 2 /* height */ + PixelFormat::SIZE+
        4 /* the extra length */ + Self::ARD_SERVER_INIT_EXTRA_FIELDS_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let _width = src.read_u16();
        let _height = src.read_u16();
        let _pixel_format = src.read_array::<{ PixelFormat::SIZE }>();
        let extra_length: usize = cast_length!(src.read_u32(), "ARD server init extra length")?;
        let Some(name_length) = extra_length.checked_sub(Self::ARD_SERVER_INIT_EXTRA_FIELDS_SIZE) else {
            return Err(Error::InvalidMessage {
                name: "ARD server init",
                field: "extra length",
                reason: "the extra length is too small to contain the name",
            });
        };
        let Some(frame_length) = Self::FIXED_PART_SIZE.checked_add(name_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame length",
            });
        };
        Ok(Some(frame_length))
    }
}

impl Encode for ArdServerInit<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u16(self.framebuffer_width);
        dst.write_u16(self.framebuffer_height);

        self.pixel_format.write(dst);

        let Some(extra_length) = Self::ARD_SERVER_INIT_EXTRA_FIELDS_SIZE.checked_add(self.name.len()) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "extra length",
            });
        };
        dst.write_u32(cast_length!(extra_length, "ARD server init extra length")?);
        dst.write_u16(self.reserved);
        dst.write_u32(self.server_flags);
        dst.write_array(&self.server_commands);
        dst.write_slice(self.name.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(self.name.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'de> Decode<'de> for ArdServerInit<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);
        let framebuffer_width = src.read_u16();
        let framebuffer_height = src.read_u16();
        let pixel_format = PixelFormat::read(src)?;

        let extra_length: usize = cast_length!(src.read_u32(), "ARD server init extra length")?;

        let reserved = src.read_u16();
        let server_flags = src.read_u32();

        let server_commands = src.read_array::<{ ArdServerInit::ARD_SERVER_COMMANDS_SIZE }>();

        let Some(name_length) = extra_length.checked_sub(Self::ARD_SERVER_INIT_EXTRA_FIELDS_SIZE) else {
            return Err(Error::InvalidMessage {
                name: "ARD server init",
                field: "extra length",
                reason: "the extra length is too small to contain the name",
            });
        };
        ensure_size!(name: "ARD server's name", in: src, size: name_length);
        let name = VncStr::from_slice(src.read_slice(name_length));

        Ok(Self {
            framebuffer_width,
            framebuffer_height,
            pixel_format,
            reserved,
            server_flags,
            server_commands,
            name,
        })
    }
}
