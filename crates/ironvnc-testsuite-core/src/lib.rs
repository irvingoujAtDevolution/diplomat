#![doc = include_str!("../README.md")]

use ironard_impl::{AskToControlSecurityHandshake, AskToObserveSecurityHandshake};
use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdMvs, ZlibHalftone};
use ironrealvnc_impl::{RsaAesNeSecurityHandshake, RsaAesSecurityHandshake};
use irontightvnc_impl::TightSecurityHandshake;
use ironultravnc_impl::{MsLogon2SecurityHandshake, UltraSecurityHandshake};
use ironvencrypt_impl::VeNCryptSecurityHandshake;
use ironvnc_connector::{ConnectorResult, GenericAuthIdentity, SecurityHandshake, SecuritySelector};
use ironvnc_core::{
    Decode, DecodeOwned, Encode, FindLength, ReadCursor, SecurityType, WriteCursor, define_encoding_set,
};
use ironvnc_rfbext_impl::DhSecurityHandshake;
use ironvnc_rfbext_pdu::copy_rect::CopyRect;
use ironvnc_rfbext_pdu::desktop_name::DesktopName;
use ironvnc_rfbext_pdu::encoding::{Hextile, JpegHigh, JpegLow, Tight, TightPng, Zlib};
use ironvnc_rfbext_pdu::last_rect::LastRect;
use ironvnc_rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize};
use ironvnc_rfc6143_impl::{NoSecurityHandshake, VncAuthenticationHandshake};
use ironvnc_rfc6143_pdu::encoding::{Cursor, Raw};
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCursorPosition, VmrcCursorState, VmrcCursorUpdate, VmrcKeyRepeatInfo, VmrcLedState,
    VmrcServerCaps, VmrcStampUpdate,
};

pub mod ard;
pub mod connector;
pub mod fs;
pub mod graphics;
pub mod idrac;
pub mod macros;
pub mod rand;
pub mod realvnc;
pub mod rfb;
pub mod tight;
pub mod ultra;
pub mod vencrypt;
pub mod vmrc;

define_encoding_set! {
    /// The set of all encodings supported by IronVNC
    pub struct TestEncodingSet => enum TestEncoding {
        Raw,
        Zlib,
        Hextile,
        Tight,
        TightPng,
        Cursor,
        ExtendedDesktopSize,
        ZlibHalftone,
        ArdMvs,
        ArdDisplayInfo,
        ArdDisplayInfo2,
        ArdCursorImageAlpha,
        ArdCursorPosition,
        DesktopSize,
        CopyRect,
        DesktopName,
        LastRect,
        JpegHigh,
        JpegLow,
        VmrcCacheUpdate,
        VmrcStampUpdate,
        VmrcKeyRepeatInfo,
        VmrcCursorPosition,
        VmrcLedState,
        VmrcCursorUpdate,
        VmrcServerCaps,
        VmrcCursorState,
    }
}

#[derive(Copy, Clone, Debug)]
pub struct TestCoreSecuritySelector;

impl SecuritySelector for TestCoreSecuritySelector {
    fn select_security(
        &self,
        types: &[SecurityType],
        version: ProtocolVersion,
        auth_identity: &mut GenericAuthIdentity,
    ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
        if types.contains(&SecurityType::TIGHT) {
            Ok(Some(Box::new(TightSecurityHandshake::new(auth_identity.try_into()?))))
        } else if types.contains(&SecurityType::VENCRYPT) {
            Ok(Some(Box::new(VeNCryptSecurityHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::RSA_AES) {
            Ok(Some(Box::new(RsaAesSecurityHandshake::new(auth_identity.try_into()?)?)))
        } else if types.contains(&SecurityType::RSA_AES_UNENCRYPTED) {
            Ok(Some(Box::new(RsaAesNeSecurityHandshake::new(
                auth_identity.try_into()?,
            )?)))
        } else if types.contains(&SecurityType::MSLOGONII_AUTHENTICATION) {
            Ok(Some(Box::new(MsLogon2SecurityHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::DIFFIE_HELLMAN_AUTHENTICATION) && auth_identity.username.is_some() {
            Ok(Some(Box::new(DhSecurityHandshake::new(auth_identity.try_into()?))))
        } else if types.contains(&SecurityType::ARD_ASK_TO_OBSERVE) && auth_identity.username.is_some() {
            Ok(Some(Box::new(AskToObserveSecurityHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::ARD_ASK_TO_CONTROL) && auth_identity.username.is_some() {
            Ok(Some(Box::new(AskToControlSecurityHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::ULTRA) {
            Ok(Some(Box::new(UltraSecurityHandshake::new(
                auth_identity.try_into()?,
                self.boxed_clone(),
                version,
            ))))
        } else if types.contains(&SecurityType::VNC_AUTHENTICATION) && auth_identity.password.is_some() {
            Ok(Some(Box::new(VncAuthenticationHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::NONE) {
            Ok(Some(Box::new(NoSecurityHandshake)))
        } else {
            Ok(None)
        }
    }

    fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
        Box::new(Self)
    }
}

pub fn assert_amount_wrote_equal_frame_length_property<T>(message: T)
where
    T: core::fmt::Debug + Encode + PartialEq,
{
    let expected_frame_length = message.frame_length();
    let mut dst = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut dst);
    message.encode_cursor(&mut cursor).expect("message payload");
    assert!(cursor.eof());
    assert_eq!(cursor.pos(), expected_frame_length);
}

pub fn assert_consumed_equal_frame_length_property<'a, T>(src: &'a [u8])
where
    T: core::fmt::Debug + Decode<'a> + FindLength + PartialEq,
{
    let frame_length = T::find_frame_length(src)
        .expect("find_frame_length failed")
        .expect("required length");
    assert!(src.len() >= frame_length);

    let mut cursor = ReadCursor::new(src);
    let cursor_len_before = cursor.len();
    let _ = T::decode_cursor(&mut cursor).expect("message");
    let cursor_len_after = cursor.len();

    // Make sure we consumed as much bytes as expected
    assert_eq!(cursor_len_before - cursor_len_after, frame_length, "frame length");
    assert_eq!(cursor.pos(), frame_length, "cursor position");
}

pub fn assert_decode_encode_round_trip_property<'a, T>(original_payload: &'a [u8])
where
    T: core::fmt::Debug + Decode<'a> + Encode + PartialEq,
{
    let decoded = T::decode(original_payload).expect("message");
    let round_tripped_payload = decoded.encode_vec().expect("message payload");
    pretty_assertions::assert_eq!(original_payload, round_tripped_payload);
}

pub fn assert_encode_decode_round_trip_property<T>(message: T)
where
    T: core::fmt::Debug + Encode + DecodeOwned + FindLength + PartialEq,
{
    let buf = message.encode_vec().expect("message payload");

    let expected_length = T::find_frame_length(&buf)
        .expect("find_frame_length failed")
        .expect("frame length");
    assert_eq!(buf.len(), expected_length, "expected length");

    let round_tripped_message = T::decode_owned(&buf).expect("message");

    pretty_assertions::assert_eq!(message, round_tripped_message, "round tripped message");
}
