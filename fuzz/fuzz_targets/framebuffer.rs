#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|context: ironvnc_fuzzing::generators::FramebufferContext| {
    ironvnc_fuzzing::oracles::framebuffer::oracle(context);
});
