#![feature(test)]

extern crate test;

pub mod helper;

const WIDTH: usize = 1200;
const HEIGHT: usize = 900;

#[bench]
fn bench_decode(b: &mut test::Bencher) {
    let codec = core::env!("IRONVNC_BENCH_CODEC", "IRONVNC_BENCH_CODEC must be set");
    let updates_folder = core::env!(
        "IRONVNC_BENCH_UPDATES_FOLDER",
        "IRONVNC_BENCH_UPDATES_FOLDER must be set"
    );

    if codec == crate::helper::ZLIB_CODEC_NAME {
        // I can't down-cast [`Box<dyn PixelsDecoder`] without changes to the traits,
        // so I choose to add a little bit more boilerplate instead.
        let (updates, mut framebuffer, mut decoder) =
            helper::prepare_zlib(updates_folder, WIDTH, HEIGHT, ironvnc_core::PixelFormat::BPP32_COMMON);
        b.iter(|| {
            helper::decode_routine(&updates, &mut decoder, core::hint::black_box(&mut framebuffer));

            // We need to reset the decoder since the bench will run the same files several times.
            decoder.reset(true);
        });
    } else {
        let (updates, mut framebuffer, mut decoder) = helper::prepare(
            codec,
            updates_folder,
            WIDTH,
            HEIGHT,
            ironvnc_core::PixelFormat::BPP32_COMMON,
        );
        b.iter(|| {
            helper::decode_routine(
                &updates,
                core::hint::black_box(&mut decoder),
                core::hint::black_box(&mut framebuffer),
            );
        });
    };
}
