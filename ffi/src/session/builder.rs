use ffi::MustPoll;

enum PresetInner {
    RFC6143,
    Rfbext,
    Ultra,
    Ard {
        session_key: ironvnc::core::Secret<[u8; 16]>,
    },
    ArdAvc,
}

enum SetupActionInner {
    SetViewerInfoAction,
    ArdAutoPasteboardActionSync,
    ArdAutoPasteboardActionManual,
}

#[diplomat::bridge]
pub mod ffi {
    use rand::rand_core::SeedableRng as _;
    use rand::rngs::{ChaCha20Rng, SysRng};

    use super::encodings::DotnetEncodingSet;
    use super::{PresetInner, SetupActionInner};
    use crate::connector::security_handshake::ffi::AuthenticatedData;
    use crate::consume;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    use crate::rfc6143_pdu::ffi::ProtocolVersion;
    use crate::rfc6143_pdu::initialisation::ffi::ServerInit;
    use crate::session::ffi::Session;

    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct SessionBuilder(pub Option<ironvnc::session::SessionBuilder>);

    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct Preset(PresetInner);

    impl Preset {
        pub fn new_rfc6143() -> Box<Preset> {
            Box::new(Preset(PresetInner::RFC6143))
        }

        pub fn new_rfbext() -> Box<Preset> {
            Box::new(Preset(PresetInner::Rfbext))
        }

        pub fn new_ultra() -> Box<Preset> {
            Box::new(Preset(PresetInner::Ultra))
        }

        pub fn new_ard(session_key: &AuthenticatedData) -> Box<Preset> {
            let ironvnc::connector::AuthenticatedData::ArdSessionKey(session_key) = &session_key.0;
            Box::new(Preset(PresetInner::Ard {
                session_key: session_key.clone(),
            }))
        }

        pub fn new_ard_avc() -> Box<Preset> {
            Box::new(Preset(PresetInner::ArdAvc))
        }
    }

    #[diplomat::opaque]
    pub struct SetupAction(SetupActionInner);

    impl SetupAction {
        pub fn new_set_viewer_info_action() -> Box<SetupAction> {
            Box::new(SetupAction(SetupActionInner::SetViewerInfoAction))
        }

        pub fn new_ard_auto_pasteboard_action_sync() -> Box<SetupAction> {
            Box::new(SetupAction(SetupActionInner::ArdAutoPasteboardActionSync))
        }

        pub fn new_ard_auto_pasteboard_action_manual() -> Box<SetupAction> {
            Box::new(SetupAction(SetupActionInner::ArdAutoPasteboardActionManual))
        }
    }

    impl SessionBuilder {
        pub fn new(server_init: &ServerInit) -> Box<SessionBuilder> {
            let server_init = server_init.0.boxed_clone();
            let builder = ironvnc::session::Session::builder(server_init, ironvnc::graphics::PixelLayout::Bgra);
            Box::new(SessionBuilder(Some(builder)))
        }

        pub fn with_default_encoding(&mut self) -> Result<(), Box<IronVncError>> {
            let builder = consume!(self);
            self.0 = Some(builder.with_encoding_set(DotnetEncodingSet));
            Ok(())
        }

        /// # Panics
        ///
        /// Panics if failed to construct a rand.
        pub fn with_preset(&mut self, preset: &Preset) -> Result<(), Box<IronVncError>> {
            let builder = consume!(self);

            self.0 = Some(match &preset.0 {
                PresetInner::RFC6143 => builder.with_preset(ironvnc::rfc6143_impl::rfc6143_preset),
                PresetInner::Rfbext => builder.with_preset(ironvnc::rfbext_impl::RfbextPreset),
                PresetInner::Ultra => builder.with_preset(ironvnc::ultravnc_impl::UltraPreset),
                PresetInner::Ard { session_key } => {
                    builder.with_preset(ironvnc::ard_impl::ArdPreset::new(session_key.clone()))
                }
                PresetInner::ArdAvc => {
                    let rand = ChaCha20Rng::try_from_rng(&mut SysRng).expect("failed to construct ChaCha20Rng");
                    builder.with_preset(ironvnc::ard_avc_impl::ArdAvcPreset::new_with_platform_hevc_decoder(
                        Box::new(rand),
                    ))
                }
            });

            Ok(())
        }

        pub fn with_default_encoding_filter(
            &mut self,
            protocol_version: &ProtocolVersion,
        ) -> Result<(), Box<IronVncError>> {
            let builder = consume!(self);

            let use_ard = protocol_version.0 == ironvnc::rfc6143_pdu::handshake::ProtocolVersion::V_ARD;

            self.0 = Some(builder.with_encoding_filter(move |id| {
                match id {
                    // FIXME: should depends on weater the client supports ARD or not
                    ironvnc::core::EncodingId::ARD_CURSOR_POSITION
                    | ironvnc::core::EncodingId::ARD_DISPLAY_INFO
                    | ironvnc::core::EncodingId::ARD_CURSOR_IMAGE_ALPHA
                    | ironvnc::core::EncodingId::ARD_DISPLAY_INFO_2 => use_ard,

                    // ARD_AVC is experimental, don't allow it by default.
                    ironvnc::core::EncodingId::ARD_AVC => false,

                    // Allow everything else by default.
                    _ => true,
                }
            }));
            Ok(())
        }

        pub fn with_desktop_size(&mut self, width: u16, height: u16) -> Result<(), Box<IronVncError>> {
            let builder = consume!(self);

            self.0 = Some(builder.with_desktop_size(ironvnc::session::DesktopSize { width, height }, 0));
            Ok(())
        }

        /// Like [`with_default_encoding_filter`](Self::with_default_encoding_filter), but also forces
        /// a specific framebuffer encoding: only `encoding_id` is kept among the mutually-exclusive
        /// pixel encodings advertised by the default set. `Raw` (the mandatory fallback), `CopyRect`,
        /// and pseudo-encodings are always kept. `encoding_id` is an RFB encoding number (e.g. Zlib=6,
        /// ARD MVS=1011). Use this instead of `with_default_encoding_filter` when forcing an encoding.
        pub fn with_forced_encoding(
            &mut self,
            protocol_version: &ProtocolVersion,
            encoding_id: i32,
        ) -> Result<(), Box<IronVncError>> {
            use ironvnc::core::EncodingId;

            let builder = consume!(self);

            let use_ard = protocol_version.0 == ironvnc::rfc6143_pdu::handshake::ProtocolVersion::V_ARD;
            let forced = EncodingId::from_i32(encoding_id);

            self.0 = Some(builder.with_encoding_filter(move |id| {
                // Same ARD pseudo-encoding gating as the default filter.
                if matches!(
                    id,
                    EncodingId::ARD_CURSOR_POSITION
                        | EncodingId::ARD_DISPLAY_INFO
                        | EncodingId::ARD_CURSOR_IMAGE_ALPHA
                        | EncodingId::ARD_DISPLAY_INFO_2
                ) && !use_ard
                {
                    return false;
                }

                // Restrict the selectable framebuffer encodings to the forced one; always keep Raw,
                // CopyRect, and everything else (pseudo-encodings).
                match id {
                    EncodingId::ARD_AVC
                    | EncodingId::ARD_MVS
                    | EncodingId::ZLIB_HALFTONE
                    | EncodingId::ZLIB_16GRAY
                    | EncodingId::ZLIB_THOUSANDS
                    | EncodingId::ZLIB
                    | EncodingId::HEXTILE => id == forced,
                    _ => true,
                }
            }));
            Ok(())
        }

        /// Requests a client pixel format via `SetPixelFormat`, letting the caller choose the color
        /// depth / channel layout instead of using the server's native format. Fields map to the RFB
        /// `PIXEL_FORMAT` structure. `bits_per_pixel` must be 8, 16, or 32.
        #[expect(
            clippy::too_many_arguments,
            reason = "mirrors the RFB PIXEL_FORMAT structure one-to-one"
        )]
        pub fn with_source_pixel_format(
            &mut self,
            bits_per_pixel: u8,
            depth: u8,
            big_endian: bool,
            true_color: bool,
            red_max: u16,
            green_max: u16,
            blue_max: u16,
            red_shift: u8,
            green_shift: u8,
            blue_shift: u8,
        ) -> Result<(), Box<IronVncError>> {
            let bits_per_pixel = match bits_per_pixel {
                8 => ironvnc::core::BitsPerPixel::Bpp8,
                16 => ironvnc::core::BitsPerPixel::Bpp16,
                32 => ironvnc::core::BitsPerPixel::Bpp32,
                _ => return Err(IronVncErrorKind::Generic.into()),
            };

            let pixel_format = ironvnc::core::PixelFormat {
                bits_per_pixel,
                depth,
                big_endian,
                true_color,
                red_max,
                green_max,
                blue_max,
                red_shift,
                green_shift,
                blue_shift,
            };

            let builder = consume!(self);
            self.0 = Some(builder.with_source_pixel_format(pixel_format));
            Ok(())
        }

        pub fn with_setup_action(&mut self, set_up_action: &SetupAction) -> Result<(), Box<IronVncError>> {
            let builder = consume!(self);
            match set_up_action.0 {
                SetupActionInner::SetViewerInfoAction => {
                    self.0 = Some(builder.with_setup_action(ironvnc::ard_impl::SetViewerInfoAction))
                }
                SetupActionInner::ArdAutoPasteboardActionSync => {
                    self.0 = Some(builder.with_setup_action(ironvnc::ard_impl::ArdAutoPasteboardAction::sync()))
                }
                SetupActionInner::ArdAutoPasteboardActionManual => {
                    self.0 = Some(builder.with_setup_action(ironvnc::ard_impl::ArdAutoPasteboardAction::manual()))
                }
            }

            Ok(())
        }

        pub fn build(&mut self) -> Result<Box<BuilderBuildResult>, Box<IronVncError>> {
            let builder = consume!(self);

            let (session, must_poll) = builder.build()?;

            Ok(Box::new(BuilderBuildResult {
                session: Some(session),
                must_poll: Some(must_poll),
            }))
        }
    }

    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct BuilderBuildResult {
        pub session: Option<ironvnc::session::Session>,
        pub must_poll: Option<ironvnc::session::MustPoll>,
    }

    impl BuilderBuildResult {
        /// Moves the built session out of this result. This can only succeed once.
        pub fn take_session(&mut self) -> Result<Box<Session>, Box<IronVncError>> {
            self.session
                .take()
                .map(|session| Box::new(Session(session)))
                .ok_or_else(|| IronVncErrorKind::Consumed.into())
        }

        /// Moves the initial polling state out of this result. This can only succeed once.
        pub fn take_must_poll(&mut self) -> Result<Box<MustPoll>, Box<IronVncError>> {
            self.must_poll
                .take()
                .map(|must_poll| Box::new(MustPoll(Some(must_poll))))
                .ok_or_else(|| IronVncErrorKind::Consumed.into())
        }
    }

    #[diplomat::opaque_mut]
    pub struct MustPoll(pub Option<ironvnc::session::MustPoll>);
}

impl From<ironvnc::session::MustPoll> for MustPoll {
    fn from(value: ironvnc::session::MustPoll) -> Self {
        Self(Some(value))
    }
}

pub mod encodings {
    use ironvnc::ard_avc_pdu::ArdAvc;
    use ironvnc::ard_pdu::{
        ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdMvs, Zlib16Gray, ZlibHalftone,
        ZlibThousands,
    };
    use ironvnc::core::define_encoding_set;
    use ironvnc::rfbext_pdu::continuous_updates::ContinuousUpdates;
    use ironvnc::rfbext_pdu::copy_rect::CopyRect;
    use ironvnc::rfbext_pdu::desktop_name::DesktopName;
    use ironvnc::rfbext_pdu::encoding::{ExtendedClipboard, Hextile, Zlib};
    use ironvnc::rfbext_pdu::fence::Fence;
    use ironvnc::rfbext_pdu::last_rect::LastRect;
    use ironvnc::rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize};
    use ironvnc::rfc6143_pdu::encoding::{Cursor, Raw};

    define_encoding_set! {
        /// Encoding set supported by IronVNC web viewer
        pub struct DotnetEncodingSet => enum IronEncoding {
            // -- Encodings -- //
            // The order in which we specify them is used as a hint to the server for the client preference.
            ArdAvc,
            ArdMvs,
            ZlibThousands,
            Zlib16Gray,
            ZlibHalftone,
            Zlib,
            Hextile,
            Raw,
            CopyRect,

            // -- Pseudo-encodings -- //
            // The order doesn’t matter.
            Cursor,
            ExtendedDesktopSize,
            ExtendedClipboard,
            ArdDisplayInfo,
            ArdDisplayInfo2,
            ArdCursorImageAlpha,
            ArdCursorPosition,
            DesktopSize,
            ContinuousUpdates,
            Fence,
            DesktopName,
            LastRect,
        }
    }
}
