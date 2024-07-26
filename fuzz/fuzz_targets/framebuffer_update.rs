#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|message: ironvnc_fuzzing::generators::FramebufferUpdateMessage| {
    ironvnc_fuzzing::oracles::framebuffer_update_round_trip::oracle(message);
});
