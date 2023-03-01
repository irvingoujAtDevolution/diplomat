#[macro_export]
macro_rules! expect_next_frame {
    ($pdu_ty:ident, $bytes:expr) => {{
        use ironvnc_pdu::PduDecode as _;
        $crate::NextFrameInfo::expected($pdu_ty::find_frame_length($bytes).ok(), $pdu_ty::HINT)
    }};
}
