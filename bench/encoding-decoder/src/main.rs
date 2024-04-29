use std::env::args;
use std::{fs, io};

extern crate ironard_mvs;
extern crate ironvnc_core;
extern crate ironvnc_graphics;
extern crate ironvnc_rfbext_impl;
extern crate ironvnc_rfc6143_impl;

use ironard_mvs::MvsDecoder;
use ironvnc_core::{BitsPerPixel, PixelFormat};
use ironvnc_graphics::{Framebuffer, PixelsDecoder, COLOR_DARK};
use ironvnc_rfbext_impl::{TightDecoder, ZlibDecoder};
use ironvnc_rfc6143_impl::raw::RawDecoder;

const MVS_CODEC_NAME: &str = "mvs";
const ZLIB_CODEC_NAME: &str = "zlib";
const TIGHT_CODEC_NAME: &str = "tight";

const ALLOWED_CODECS: [&str; 3] = [ZLIB_CODEC_NAME, MVS_CODEC_NAME, TIGHT_CODEC_NAME];

// TODO: Width and height should be configure through CLI. 
const WIDTH: usize = 1280;
const HEIGHT: usize = 720;

struct Update {
    encoded: Vec<u8>,
    x: u16,
    y: u16,
    width: u16,
    height: u16,
}

fn main() {
    let mut args = args().skip(1);

    let codec = args.next().expect("codec name must be specified");
    if !ALLOWED_CODECS.contains(&codec.as_str()) {
        panic!("Unknown codec: {}. Expected any of {ALLOWED_CODECS:?}", codec);
    }

    let updates_folder = args.next().expect("a folder with updates must specified");
    let updates = load_updates_from_dir(&updates_folder).expect("failed to load updates from the specified folder");

    let pixel_format = PixelFormat {
        bits_per_pixel: BitsPerPixel::Bpp32,
        depth: 24,
        big_endian: false,
        true_color: true,
        red_max: 255,
        green_max: 255,
        blue_max: 255,
        red_shift: 16,
        green_shift: 8,
        blue_shift: 0,
    };

    let mut framebuffer = Framebuffer::new(WIDTH, HEIGHT, COLOR_DARK);
    let decoder: Box<dyn PixelsDecoder> = if codec == MVS_CODEC_NAME {
        Box::new(MvsDecoder::new(WIDTH, HEIGHT).unwrap())
    } else if codec == TIGHT_CODEC_NAME {
        Box::new(TightDecoder::new(pixel_format).unwrap())
    } else {
        Box::new(ZlibDecoder::new(RawDecoder::new(pixel_format)))
    };

    decoder_routine(updates, decoder, &mut framebuffer);
}

// Naming format - <frame-id>-<x>-<y>-<width>-<height>.bin
fn parse_rectangle_info_from_filename(filename: &str) -> (u16, u16, u16, u16) {
    let mut splitted = filename.split('-');

    let _frame_id = splitted.next().unwrap();

    let x = splitted.next().unwrap().parse::<u16>().unwrap();
    let y = splitted.next().unwrap().parse::<u16>().unwrap();

    let width = splitted.next().unwrap().parse::<u16>().unwrap();
    let height = splitted.next().unwrap().parse::<u16>().unwrap();

    (x, y, width, height)
}

fn load_updates_from_dir(path: &str) -> io::Result<Vec<Update>> {
    let mut entries = fs::read_dir(path)?
        .map(|res| res.map(|e| e.path()))
        .collect::<Result<Vec<_>, io::Error>>()?;

    // The order in which `read_dir` returns entries is not guaranteed. If reproducible
    // ordering is required the entries should be explicitly sorted.
    entries.sort_by_key(|path| {
        let file_name = path.file_name().unwrap().to_str().unwrap();
        let frame_id = file_name.split('-').next().unwrap();
        frame_id.parse::<u16>().unwrap()
    });

    let mut updates = Vec::with_capacity(entries.len());
    for entry in entries.into_iter() {
        let filename = entry.file_stem().unwrap().to_str().unwrap();
        let (x, y, width, height) = parse_rectangle_info_from_filename(filename);

        let encoded = fs::read(entry)?;

        updates.push(Update {
            encoded,
            x,
            y,
            width,
            height,
        })
    }

    Ok(updates)
}

fn decoder_routine(updates: Vec<Update>, mut decoder: Box<dyn PixelsDecoder>, framebuffer: &mut Framebuffer) {
    for update in updates.into_iter() {
        let Update {
            encoded,
            x,
            y,
            width,
            height,
        } = update;

        let region = ironvnc_graphics::Region {
            left: usize::from(x),
            top: usize::from(y),
            width: usize::from(width),
            height: usize::from(height),
        };

        decoder.decode(&encoded, region, framebuffer).expect("decoding failed");
    }
}
