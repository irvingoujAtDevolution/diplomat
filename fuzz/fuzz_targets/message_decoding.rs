#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    ironvnc_fuzzing::oracles::message_decoding::oracle(data);
});
