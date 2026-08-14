#[diplomat::bridge]
pub mod ffi {
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    use crate::session::action::ActionInner;
    use crate::session::action::ffi::Action;
    use crate::utils::ffi::VecU8;
    use crate::{borrow, consume};

    // --- ArdAvcSession (SRTP encryption/decryption) ---

    /// An ARD AVC session that handles SRTP encryption/decryption.
    ///
    /// The FFI consumer manages their own UDP socket and uses this type
    /// to decrypt incoming packets and encrypt outgoing RTCP packets.
    // SRTP session with master keys — free promptly when media stops.
    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct ArdAvcSession(pub ironard_avc_transport::ArdAvcSession);

    impl ArdAvcSession {
        /// Creates a new ARD AVC session with the given SRTP master keys.
        ///
        /// `send_master_key` and `recv_master_key` must each be exactly 46 bytes
        /// (32-byte key + 14-byte salt).
        pub fn new(
            is_ipv6: bool,
            send_master_key: &[u8],
            recv_master_key: &[u8],
        ) -> Result<Box<ArdAvcSession>, Box<IronVncError>> {
            if send_master_key.len() != 46 || recv_master_key.len() != 46 {
                return Err(IronVncErrorKind::Generic.into());
            }

            let send_key: [u8; 46] = send_master_key.try_into().map_err(|_| IronVncErrorKind::Generic)?;
            let recv_key: [u8; 46] = recv_master_key.try_into().map_err(|_| IronVncErrorKind::Generic)?;
            let session = ironard_avc_transport::ArdAvcSession::new(
                is_ipv6,
                ironvnc::core::Secret::new(send_key),
                ironvnc::core::Secret::new(recv_key),
            )
            .map_err(|_| IronVncErrorKind::Generic)?;

            Ok(Box::new(ArdAvcSession(session)))
        }

        /// Decrypts a raw packet received from the network.
        ///
        /// Pass the raw encrypted UDP payload here. Returns an
        /// [`ArdAvcMessage`] containing the decrypted data.
        pub fn decrypt_received_packet(&mut self, raw: &[u8]) -> Result<Box<ArdAvcMessage>, Box<IronVncError>> {
            let outcome = self
                .0
                .decrypt_received_packet(raw)
                .map_err(|_| IronVncErrorKind::Generic)?;
            let message = ironvnc::ard_avc_impl::ArdAvcMessage {
                bytes: outcome.bytes,
                network_packet_size: outcome.network_packet_size,
                is_rtp: outcome.is_rtp,
                arrival_time: outcome.arrival_time,
            };
            Ok(Box::new(ArdAvcMessage(Some(message))))
        }

        /// Encrypts an RTCP packet for sending over the network.
        ///
        /// Returns the encrypted bytes that should be sent over the UDP socket.
        pub fn encrypt_rtcp(&mut self, bytes: &[u8]) -> Result<Box<VecU8>, Box<IronVncError>> {
            let session = &mut self.0;
            let encrypted = session.encrypt_rtcp(bytes).map_err(|_| IronVncErrorKind::Generic)?;
            Ok(Box::new(VecU8(encrypted)))
        }
    }

    // --- ArdAvcMessage ---

    /// An ARD AVC message ready to be fed into a session as an action.
    // Decrypted media packet payload.
    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct ArdAvcMessage(pub Option<ironvnc::ard_avc_impl::ArdAvcMessage>);

    impl ArdAvcMessage {
        /// Wraps this message as a new video packet action.
        pub fn into_video_action(&mut self) -> Result<Box<Action>, Box<IronVncError>> {
            let message = consume!(self);
            Ok(Box::new(Action(Some(ActionInner::ArdAvcNewVideoPacket(
                ironvnc::ard_avc_impl::ArdAvcNewVideoPacketAction(message),
            )))))
        }

        /// Wraps this message as a new audio packet action.
        pub fn into_audio_action(&mut self) -> Result<Box<Action>, Box<IronVncError>> {
            let message = consume!(self);
            Ok(Box::new(Action(Some(ActionInner::ArdAvcNewAudioPacket(
                ironvnc::ard_avc_impl::ArdAvcNewAudioPacketAction(message),
            )))))
        }
    }

    // --- ArdAvcEvent ---

    /// Discriminator for [`ArdAvcEvent`] variants.
    pub enum ArdAvcEventEnum {
        /// The server requested opening an ARD AVC session.
        SessionOpen,
        /// The server requested closing the ARD AVC session.
        SessionClosed,
        /// An audio RTCP response that must be sent to the server.
        AudioRtcpResponse,
        /// A video RTCP response that must be sent to the server.
        VideoRtcpResponse,
    }

    /// An ARD AVC event extracted from a `Custom` session event.
    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct ArdAvcEvent(pub Option<ironvnc::ard_avc_impl::ArdAvcEvent>);

    impl ArdAvcEvent {
        #[diplomat::attr(auto, getter = "enum_type")]
        pub fn get_enum_type(&self) -> Result<ArdAvcEventEnum, Box<IronVncError>> {
            let event = borrow!(self);
            let res = match event {
                ironvnc::ard_avc_impl::ArdAvcEvent::ArdAvcSessionOpen(_) => ArdAvcEventEnum::SessionOpen,
                ironvnc::ard_avc_impl::ArdAvcEvent::ArdAvcSessionClosed => ArdAvcEventEnum::SessionClosed,
                ironvnc::ard_avc_impl::ArdAvcEvent::ArdAvcAudioRtcpResponse(_) => ArdAvcEventEnum::AudioRtcpResponse,
                ironvnc::ard_avc_impl::ArdAvcEvent::ArdAvcVideoRtcpResponse(_) => ArdAvcEventEnum::VideoRtcpResponse,
            };
            Ok(res)
        }

        /// Extracts the session open data. Returns `IncorrectEnumType` if variant is not `SessionOpen`.
        pub fn take_session_open(&mut self) -> Result<Box<ArdAvcSessionOpen>, Box<IronVncError>> {
            let event = consume!(self);
            match event {
                ironvnc::ard_avc_impl::ArdAvcEvent::ArdAvcSessionOpen(open) => Ok(Box::new(ArdAvcSessionOpen(open))),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        /// Extracts the audio RTCP response bytes. Returns `IncorrectEnumType` if variant is not `AudioRtcpResponse`.
        pub fn take_audio_rtcp_response(&mut self) -> Result<Box<VecU8>, Box<IronVncError>> {
            let event = consume!(self);
            match event {
                ironvnc::ard_avc_impl::ArdAvcEvent::ArdAvcAudioRtcpResponse(bytes) => Ok(Box::new(VecU8(bytes))),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        /// Extracts the video RTCP response bytes. Returns `IncorrectEnumType` if variant is not `VideoRtcpResponse`.
        pub fn take_video_rtcp_response(&mut self) -> Result<Box<VecU8>, Box<IronVncError>> {
            let event = consume!(self);
            match event {
                ironvnc::ard_avc_impl::ArdAvcEvent::ArdAvcVideoRtcpResponse(bytes) => Ok(Box::new(VecU8(bytes))),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }
    }

    // --- ArdAvcSessionOpen ---

    /// Data for opening an ARD AVC session (ports and SRTP keys).
    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct ArdAvcSessionOpen(pub ironvnc::ard_avc_impl::ArdAvcSessionOpen);

    impl ArdAvcSessionOpen {
        /// The UDP port for audio.
        #[diplomat::attr(auto, getter = "audio_port")]
        pub fn get_audio_port(&self) -> u16 {
            self.0.audio_port
        }

        /// The UDP port for video.
        #[diplomat::attr(auto, getter = "video_port")]
        pub fn get_video_port(&self) -> u16 {
            self.0.video_port
        }

        /// Copies the 46-byte audio send master key into `out`.
        pub fn copy_audio_send_master_key(&self, out: &mut [u8]) -> Result<(), Box<IronVncError>> {
            if out.len() < 46 {
                return Err(IronVncErrorKind::BufferTooSmall.into());
            }
            out[..46].copy_from_slice(self.0.audio_send_master_key.as_ref());
            Ok(())
        }

        /// Copies the 46-byte audio recv master key into `out`.
        pub fn copy_audio_recv_master_key(&self, out: &mut [u8]) -> Result<(), Box<IronVncError>> {
            if out.len() < 46 {
                return Err(IronVncErrorKind::BufferTooSmall.into());
            }
            out[..46].copy_from_slice(self.0.audio_recv_master_key.as_ref());
            Ok(())
        }

        /// Copies the 46-byte video send master key into `out`.
        pub fn copy_video_send_master_key(&self, out: &mut [u8]) -> Result<(), Box<IronVncError>> {
            if out.len() < 46 {
                return Err(IronVncErrorKind::BufferTooSmall.into());
            }
            out[..46].copy_from_slice(self.0.video_send_master_key.as_ref());
            Ok(())
        }

        /// Copies the 46-byte video recv master key into `out`.
        pub fn copy_video_recv_master_key(&self, out: &mut [u8]) -> Result<(), Box<IronVncError>> {
            if out.len() < 46 {
                return Err(IronVncErrorKind::BufferTooSmall.into());
            }
            out[..46].copy_from_slice(self.0.video_recv_master_key.as_ref());
            Ok(())
        }
    }
}
