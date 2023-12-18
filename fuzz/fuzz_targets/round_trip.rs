#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|message: ironvnc_fuzzing::generators::AnyMessage<'_>| {
    ironvnc_fuzzing::oracles::round_trip::oracle(message);
});
