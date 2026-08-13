use crate::generators::{EncodingContext, EncodingContextOld};

pub fn oracle(context: EncodingContextOld<'_>) {
    if let Some(context) = EncodingContext::from_old_format(context) {
        super::encodings::oracle(context);
    }
}
