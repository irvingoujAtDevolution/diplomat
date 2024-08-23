use ffi::MustPoll;

#[diplomat::bridge]
pub mod ffi {
    use super::encodings::DotnetEncodingSet;
    use crate::consume;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    use crate::rfc6143_pdu::initialisation::ffi::OwnedServerInit;
    use crate::session::ffi::Session;

    #[diplomat::opaque]
    pub struct SessionBuilder(pub Option<ironvnc::session::SessionBuilder>);

    pub enum Preset {
        RFC6143,
        Rfbext,
        Ultra,
        Ard,
    }

    impl SessionBuilder {
        pub fn new(server_init: &OwnedServerInit) -> Box<SessionBuilder> {
            let server_init = server_init.0.clone();
            let builder = ironvnc::session::Session::builder(server_init);
            Box::new(SessionBuilder(Some(builder)))
        }

        pub fn with_default_encoding(&mut self) -> Result<(), Box<IronVncError>> {
            let builder = consume!(self);
            self.0 = Some(builder.with_encoding_set(DotnetEncodingSet));
            Ok(())
        }

        pub fn with_preset(&mut self, preset: Preset) -> Result<(), Box<IronVncError>> {
            let builder = consume!(self);

            self.0 = Some(match preset {
                Preset::RFC6143 => builder.with_preset(ironvnc::rfc6143_impl::rfc6143_preset),
                Preset::Rfbext => builder.with_preset(ironvnc::rfbext_impl::RfbextPreset),
                Preset::Ultra => builder.with_preset(ironvnc::ultravnc_impl::UltraPreset),
                Preset::Ard => todo!("ARD preset cannot be added yet"),
            });

            Ok(())
        }

        pub fn with_default_encoding_filter(&mut self) -> Result<(), Box<IronVncError>> {
            let builder = consume!(self);

            self.0 = Some(builder.with_encoding_filter(move |id| {
                match id {
                    // FIXME: should depends on weater the client supports ARD or not
                    ironvnc::core::EncodingId::ARD_CURSOR_POSITION
                    | ironvnc::core::EncodingId::ARD_DISPLAY_INFO
                    | ironvnc::core::EncodingId::ARD_CURSOR_IMAGE_ALPHA
                    | ironvnc::core::EncodingId::ARD_DISPLAY_INFO_2 => false,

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

        pub fn build(&mut self) -> Result<Box<BuilderBuildResult>, Box<IronVncError>> {
            let builder = consume!(self);

            let (session, must_poll) = builder.build();

            Ok(Box::new(BuilderBuildResult {
                session: Some(session),
                must_poll: Some(must_poll),
            }))
        }
    }

    #[diplomat::opaque]
    pub struct BuilderBuildResult {
        pub session: Option<ironvnc::session::Session>,
        pub must_poll: Option<ironvnc::session::MustPoll>,
    }

    impl BuilderBuildResult {
        pub fn get_session(&mut self) -> Result<Box<Session>, Box<IronVncError>> {
            self.session
                .take()
                .map(|session| Box::new(Session(session)))
                .ok_or_else(|| IronVncErrorKind::Consumed.into())
        }

        pub fn get_must_poll(&mut self) -> Result<Box<MustPoll>, Box<IronVncError>> {
            self.must_poll
                .take()
                .map(|must_poll| Box::new(MustPoll(Some(must_poll))))
                .ok_or_else(|| IronVncErrorKind::Consumed.into())
        }
    }

    #[diplomat::opaque]
    pub struct MustPoll(pub Option<ironvnc::session::MustPoll>);
}

impl From<ironvnc::session::MustPoll> for MustPoll {
    fn from(value: ironvnc::session::MustPoll) -> Self {
        Self(Some(value))
    }
}

pub mod encodings {
    use ironvnc::ard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdMvs};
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
            ArdMvs,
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
