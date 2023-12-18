#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|context: ironvnc_fuzzing::generators::EncodingContext<'_>| {
    ironvnc_fuzzing::oracles::encodings::oracle(context);
});
