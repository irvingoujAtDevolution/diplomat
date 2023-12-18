#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: ironvnc_fuzzing::generators::client_connector::Input<'_>| {
    ironvnc_fuzzing::oracles::client_connector::oracle(input);
});
