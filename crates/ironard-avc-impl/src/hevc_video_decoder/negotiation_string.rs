use anyhow::bail;
use ironvnc_session::SessionResult;

/// Parsed representation of the HEVC feature string.
///
/// The negotiation string is exchanged during session setup and describes which optional
/// video features are supported and which bit position within the per-frame control byte
/// each feature occupies.
#[derive(Debug, Default)]
pub struct HevcNegotiationString {
    /// Whether a feature string is provided.
    feature_string_provided: bool,
    /// Whether at least one feature is supported.
    at_least_one_feature_is_supported: bool,

    // Each feature stores the bit position within the control byte that indicates whether this feature
    // is active. `None` means the feature was not advertised in the feature string.
    rvra1: Option<u8>,
    vrae: Option<u8>,
    qs: Option<u8>,
    ch1: Option<u8>,
    cr: Option<u8>,
    cf: Option<u8>,
    fa: Option<u8>,
    pos: Option<u8>,
    pose: Option<u8>,
    hts: Option<u8>,
    eod: Option<u8>,
    rr: Option<u8>,
    qp: Option<u8>,
    sw: Option<u8>,
    lr: bool,
    mls: Option<u8>,
    unk_field_69: Option<u8>,
}

impl HevcNegotiationString {
    /// Parses the HEVC feature string provided by the client and returns a structured representation of the supported features.
    pub fn new_from_feature_string(feature_string: Option<&str>) -> SessionResult<Self> {
        const FEATURES_MAX_COUNT: usize = 100;

        let mut negotiation_string = Self::default();

        // Return early if no feature string is provided.
        let Some(feature_string) = feature_string else {
            return Ok(negotiation_string);
        };

        negotiation_string.feature_string_provided = true;

        if feature_string.len() > 148 {
            bail!(
                "feature string is too long, expected at most 148 bytes, got {}",
                feature_string.len()
            );
        }

        let mut features: [&str; FEATURES_MAX_COUNT] = [""; FEATURES_MAX_COUNT];
        let mut features_count = 0;

        // The features are divided by ';' delimiter.
        let mut features_iter = feature_string.split(';').filter(|s| !s.is_empty());

        // Skip the `FLS` feature (marker) if it's the first token.
        match features_iter.next() {
            Some("FLS") | None => {}
            Some(first) => {
                // VideoProcessing truncates each feature token to 20 bytes,
                // including the first non-FLS token.
                let safe_index = first.floor_char_boundary(first.len().min(20));
                features[features_count] = {
                    #[expect(
                        clippy::string_slice,
                        reason = "`safe_index` is guaranteed to be a valid character boundary within the string slice"
                    )]
                    &first[..safe_index]
                };
                features_count += 1;
            }
        }

        for feature in features_iter {
            // Exit the loop if we have already parsed the maximum number of features.
            if features_count == FEATURES_MAX_COUNT {
                break;
            }

            // VideoProcessing truncates each feature token to 20 bytes.
            let safe_index = feature.floor_char_boundary(feature.len().min(20));
            features[features_count] = {
                #[expect(
                    clippy::string_slice,
                    reason = "`safe_index` is guaranteed to be a valid character boundary within the string slice"
                )]
                {
                    &feature[..safe_index]
                }
            };
            features_count += 1;
        }

        // Apply each parsed feature.
        for feature in &features[..features_count] {
            let (key, value) = match feature.split_once(':') {
                Some((k, v)) => (k, parse_feature_value(v)),
                None => (*feature, None),
            };
            negotiation_string.apply_feature(key, value);
        }

        negotiation_string.at_least_one_feature_is_supported = negotiation_string.rvra1.is_some()
            || negotiation_string.qs.is_some()
            || negotiation_string.ch1.is_some()
            || negotiation_string.cr.is_some()
            || negotiation_string.fa.is_some()
            || negotiation_string.cf.is_some()
            || negotiation_string.pos.is_some()
            || negotiation_string.vrae.is_some()
            || negotiation_string.pose.is_some()
            || negotiation_string.rr.is_some()
            || negotiation_string.eod.is_some()
            || negotiation_string.hts.is_some()
            || negotiation_string.qp.is_some()
            || negotiation_string.sw.is_some()
            || negotiation_string.mls.is_some();

        Ok(negotiation_string)
    }

    /// Applies a feature.
    ///
    /// # Returns
    ///
    /// `true` if the feature was recognized and applied, `false` otherwise.
    fn apply_feature(&mut self, key: &str, value: Option<u8>) -> bool {
        // Bit positions must be in [0, 7] because the control byte is 8 bits wide.
        // Reject out-of-range values to prevent shift overflows and out-of-bounds
        // array accesses in the caller (control_byte.rs).
        let validated_value = value.filter(|&v| v < 8);

        match key {
            "LR" => self.lr = true,
            "EOD" => self.eod = validated_value,
            "RVRA1" => self.rvra1 = validated_value,
            "VRAE" => self.vrae = validated_value,
            "QS" => self.qs = validated_value,
            "CH1" => self.ch1 = validated_value,
            "CR" => self.cr = validated_value,
            "FA" => self.fa = validated_value,
            "POS" => self.pos = validated_value,
            "POSE" => self.pose = validated_value,
            "HTS" => self.hts = validated_value,
            "QP" => self.qp = validated_value,
            "SW" => self.sw = validated_value,
            "RR" => self.rr = validated_value,
            "MLS" => self.mls = validated_value,
            "CF" => self.cf = validated_value,
            _ => return false,
        }

        true
    }

    pub fn is_rr_supported(&self) -> bool {
        self.rr.is_some()
    }

    pub fn rvra1(&self) -> Option<u8> {
        self.rvra1
    }

    pub fn vrae(&self) -> Option<u8> {
        self.vrae
    }

    pub fn qs(&self) -> Option<u8> {
        self.qs
    }

    pub fn ch1(&self) -> Option<u8> {
        self.ch1
    }

    pub fn cr(&self) -> Option<u8> {
        self.cr
    }

    pub fn cf(&self) -> Option<u8> {
        self.cf
    }

    pub fn fa(&self) -> Option<u8> {
        self.fa
    }

    pub fn pos(&self) -> Option<u8> {
        self.pos
    }

    pub fn pose(&self) -> Option<u8> {
        self.pose
    }

    pub fn unk_field_69(&self) -> Option<u8> {
        self.unk_field_69
    }

    pub fn hts(&self) -> Option<u8> {
        self.hts
    }

    pub fn eod(&self) -> Option<u8> {
        self.eod
    }

    pub fn rr(&self) -> Option<u8> {
        self.rr
    }

    pub fn qp(&self) -> Option<u8> {
        self.qp
    }

    pub fn sw(&self) -> Option<u8> {
        self.sw
    }

    #[cfg(feature = "internal")]
    pub fn feature_string_provided(&self) -> bool {
        self.feature_string_provided
    }

    #[cfg(feature = "internal")]
    pub fn at_least_one_feature_is_supported(&self) -> bool {
        self.at_least_one_feature_is_supported
    }
}

/// Parses the numeric value of a feature (atoi-like).
///
/// Accepts an optional leading sign (`+`/`-`) followed by ASCII digits. Stops at the first
/// non-digit character. Negative values return `None`.
fn parse_feature_value(s: &str) -> Option<u8> {
    if s.is_empty() {
        return None;
    }

    let bytes = s.as_bytes();

    // Return `None` if the first character is not a sign or a digit.
    if bytes[0] != b'-' && bytes[0] != b'+' && !bytes[0].is_ascii_digit() {
        return None;
    }

    // Find the index of the first non-digit character.
    let mut i = 1;
    loop {
        // Break if we reached the end of the string or if the current character is not a digit.
        if i == bytes.len() || !bytes[i].is_ascii_digit() {
            break;
        }

        i += 1;
    }

    // Parse the substring containing the optional sign and digits as a signed 8-bit integer.
    // If parsing fails or if the value is negative, return `None`.
    // Otherwise, return the value as an unsigned 8-bit integer.
    let safe_index = s.floor_char_boundary(i);
    #[expect(
        clippy::string_slice,
        reason = "`safe_index` is guaranteed to be a valid character boundary within the string slice"
    )]
    s[..safe_index]
        .parse::<i8>()
        .ok()
        .and_then(|value| if value < 0 { None } else { Some(value.cast_unsigned()) })
}
