use ironard_avc_impl::HevcNegotiationString;

#[test]
fn parse_feature_string() {
    let feature_string = "XR:8/5,5/8;LF:-1;AR:8/5,5/8;HTS:2;FLS;POS:5;EOD:1;RR:3";

    let negotiation_string = HevcNegotiationString::new_from_feature_string(Some(feature_string)).unwrap();

    assert!(negotiation_string.feature_string_provided());
    assert!(negotiation_string.at_least_one_feature_is_supported());
    assert_eq!(negotiation_string.rr(), Some(3));
    assert_eq!(negotiation_string.pos(), Some(5));
    assert_eq!(negotiation_string.eod(), Some(1));
    assert_eq!(negotiation_string.hts(), Some(2));
}

#[test]
fn parse_feature_string_rejects_out_of_range_bit_positions() {
    // Bit position 10 is beyond the 8-bit control-byte range.
    let s = HevcNegotiationString::new_from_feature_string(Some("RVRA1:10")).unwrap();
    assert_eq!(s.rvra1(), None);
}
