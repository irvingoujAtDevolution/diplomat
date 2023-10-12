#[macro_export]
macro_rules! expect_next_frame {
    ($pdu_ty:ident) => {{
        use ironvnc_pdu::Pdu as _;
        $crate::NextFrameInfo::new(&$pdu_ty::find_frame_length, $pdu_ty::HINT)
    }};
}
