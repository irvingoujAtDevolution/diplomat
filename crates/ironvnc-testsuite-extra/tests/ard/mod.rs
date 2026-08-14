use ironard_avc_impl::{DecodedFrame, FrameContext, HevcVideoDecoder};
use ironard_impl::{AES128_KEY_LEN, ArdPreset};
use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdServerEncryption};
use ironvnc_core::{PixelFormat, Secret, define_encoding_set};
use ironvnc_rfc6143_pdu::initialisation::Rfc6143OwnedServerInit;
use ironvnc_session::{PixelLayout, ReadyToProcess, ResolutionQuality, Session, SessionResult};
use time::Duration;

mod avc;
mod cursor;
mod encryption;
mod scale_factor;
mod session;

const DEFAULT_RESOLUTION_QUALITY: ResolutionQuality = ResolutionQuality::High;
const DEFAULT_WIDTH: u16 = 1920;
const DEFAULT_HEIGHT: u16 = 1080;

type SessionKey = Secret<[u8; AES128_KEY_LEN]>;

pub(crate) struct DummyVideoDecoder;

impl HevcVideoDecoder for DummyVideoDecoder {
    type SampleBuffer = ();

    fn new_format_sps_pps(&mut self, _: Vec<u8>, _: Vec<u8>, _: Vec<u8>) {}

    fn create_sample_buffer(&mut self, _: &mut [Vec<u8>], _: Duration) -> SessionResult<Self::SampleBuffer> {
        Ok(())
    }

    fn decode(&mut self, _: Self::SampleBuffer, _: FrameContext) -> SessionResult<DecodedFrame> {
        Ok(DecodedFrame::default())
    }

    fn reset_target_surface_resolution(&mut self, _: u16, _: u16) -> SessionResult<()> {
        Ok(())
    }

    fn is_last_sub_frame(&self, _: usize, _: u8) -> bool {
        false
    }
}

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
                ArdServerEncryption,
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
        .with_preset(ArdPreset::new(self.session_key))
        .build()
        .expect("SessionBuilder::build shouldn't fail with valid parameters");

        session.ctx_mut().resolution_quality = self.resolution_quality;

        let ready_to_process = session.poll_end(must_poll);
        (session, ready_to_process)
    }
}
