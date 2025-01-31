extern crate alloc;

use alloc::vec::Vec;

use encoding_decoder::helper::{decode_routine, parse_rectangle_info_from_filename, Update};
use include_dir::{include_dir, Dir};
use ironvnc_core::PixelFormat;
use ironvnc_graphics::{Framebuffer, COLOR_DARK};
use ironvnc_rfbext_impl::ZlibDecoder;
use ironvnc_rfc6143_impl::raw::RawDecoder;
use wasm_bindgen::prelude::*;

const WIDTH: usize = 1200;
const HEIGHT: usize = 900;

fn load_updates_from_dir(directory: Dir) -> Vec<Update> {
    let mut updates = Vec::with_capacity(directory.entries().len());

    for entry in directory.entries().iter() {
        let filename = entry.path().file_stem().unwrap().to_str().unwrap();
        let (x, y, width, height) = parse_rectangle_info_from_filename(filename);

        let encoded = entry.as_file().unwrap().contents().to_vec();

        updates.push(Update {
            encoded,
            x,
            y,
            width,
            height,
        })
    }

    updates
}

#[wasm_bindgen]
pub fn zlib_decode_routine_n_times(info: ZlibInfo, n: usize) {
    let ZlibInfo {
        mut framebuffer,
        updates,
        mut decoder,
    } = info;

    for _ in 0..n {
        decode_routine(
            core::hint::black_box(&updates),
            &mut decoder,
            core::hint::black_box(&mut framebuffer),
        );

        // We need to reset the decoder since the bench will run the same files several times.
        decoder.reset(true);
    }
}

#[wasm_bindgen]
pub struct ZlibInfo {
    framebuffer: Framebuffer,
    updates: Vec<Update>,
    decoder: Box<ZlibDecoder>,
}

impl Default for ZlibInfo {
    fn default() -> Self {
        ZlibInfo::new()
    }
}

#[wasm_bindgen]
pub fn get_zlib_info() -> ZlibInfo {
    ZlibInfo::new()
}

#[wasm_bindgen]
impl ZlibInfo {
    #[wasm_bindgen(constructor)]
    pub fn new() -> ZlibInfo {
        let framebuffer = Framebuffer::new(WIDTH, HEIGHT, COLOR_DARK);
        let directory: Dir = include_dir!("$IRONVNC_BENCH_ZLIB_UPDATES_DIR");
        let updates = load_updates_from_dir(directory);
        let decoder = Box::new(ZlibDecoder::new(
            RawDecoder::new(PixelFormat::BPP32_COMMON).expect("RawDecoder"),
        ));

        Self {
            framebuffer,
            updates,
            decoder,
        }
    }
}
