#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|message: ironvnc_fuzzing::generators::ServerMessage| {
    ironvnc_fuzzing::oracles::server_pdus_round_trip::oracle(message);
});
