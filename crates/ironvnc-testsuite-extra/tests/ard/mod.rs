use ironard_impl::{AES128_KEY_LEN, ArdPreset};
use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2};
use ironvnc_core::{PixelFormat, Secret, define_encoding_set};
use ironvnc_rfc6143_pdu::initialisation::Rfc6143OwnedServerInit;
use ironvnc_session::{PixelLayout, ReadyToProcess, ResolutionQuality, Session};

mod cursor;
mod scale_factor;
mod session;

const DEFAULT_RESOLUTION_QUALITY: ResolutionQuality = ResolutionQuality::High;
const DEFAULT_WIDTH: u16 = 1920;
const DEFAULT_HEIGHT: u16 = 1080;

type SessionKey = Secret<[u8; AES128_KEY_LEN]>;

pub(crate) struct ArdSessionBuilder {
    resolution_quality: ResolutionQuality,
    width: u16,
    height: u16,
    session_key: SessionKey,
}

impl ArdSessionBuilder {
    pub(crate) fn new() -> Self {
        ArdSessionBuilder {
            resolution_quality: DEFAULT_RESOLUTION_QUALITY,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            session_key: Default::default(),
        }
    }

    pub(crate) fn with_resolution_quality(mut self, resolution_quality: ResolutionQuality) -> Self {
        self.resolution_quality = resolution_quality;
        self
    }

    pub(crate) fn with_width(mut self, width: u16) -> Self {
        self.width = width;
        self
    }

    pub(crate) fn with_height(mut self, height: u16) -> Self {
        self.height = height;
        self
    }

    pub(crate) fn with_session_key(mut self, session_key: SessionKey) -> Self {
        self.session_key = session_key;
        self
    }

    pub(crate) fn build(self) -> (Session, ReadyToProcess) {
        define_encoding_set! {
            pub struct ArdSessionEncodingSet => enum ArdSessionEncoding {
                ArdDisplayInfo,
                ArdDisplayInfo2,
                ArdCursorPosition,
                ArdCursorImageAlpha,
            }
        }

        let (mut session, must_poll) = Session::builder(
            Box::new(Rfc6143OwnedServerInit {
                framebuffer_width: self.width,
                framebuffer_height: self.height,
                pixel_format: PixelFormat::RGB888LE,
                name: "".into(),
            }),
            PixelLayout::Rgba,
        )
        .with_encoding_set(ArdSessionEncodingSet)
        .with_preset(ArdPreset {
            session_key: self.session_key,
        })
        .build()
        .expect("SessionBuilder::build shouldn't fail with valid parameters");

        session.ctx_mut().resolution_quality = self.resolution_quality;

        let ready_to_process = session.poll_end(must_poll);
        (session, ready_to_process)
    }
}
