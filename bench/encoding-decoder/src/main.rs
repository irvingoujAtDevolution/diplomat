use std::env::args;
use std::{fs, io};

extern crate ironard_mvs;
extern crate ironvnc_core;
extern crate ironvnc_graphics;

use ironard_mvs::MvsDecoder;
use ironvnc_core::{BitsPerPixel, PixelFormat};
use ironvnc_graphics::raw::RawDecoder;
use ironvnc_graphics::zlib::ZlibDecoder;
use ironvnc_graphics::{Framebuffer, PixelsDecoder, COLOR_DARK};

const MVS_CODEC_NAME: &str = "mvs";
const ZLIB_CODEC_NAME: &str = "zlib";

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
    if codec != MVS_CODEC_NAME && codec != ZLIB_CODEC_NAME {
        panic!(
            "Incorrect codec name: {}. Expected {MVS_CODEC_NAME} or {MVS_CODEC_NAME}",
            codec
        );
    }

    let updates_folder = args.next().expect("a folder with updates must specified");
    let updates = load_updates_from_dir(&updates_folder).expect("failed to load updates from the specified folder");

    let mut framebuffer = Framebuffer::new(WIDTH, HEIGHT, COLOR_DARK);
    if codec == MVS_CODEC_NAME {
        let decoder = MvsDecoder::new(WIDTH, HEIGHT).unwrap();

        mvs_decoder_routine(updates, decoder, &mut framebuffer);
    } else {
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
        let decoder = ZlibDecoder::new(RawDecoder::new(pixel_format));

        decoder_routine(updates, decoder, &mut framebuffer);
    }
}

// Naming format - <frame-id>-<x>-<y>-<width>-<height>.bin
fn parse_rectangle_info_from_filename(filename: &str) -> (u16, u16, u16, u16) {
    let mut splitted = filename.split('-').skip(2);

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

    println!("{entries:?}");

    let mut updates = Vec::with_capacity(entries.len());
    for entry in entries.into_iter() {
        let filename = entry.file_name().unwrap().to_str().unwrap();
        let (x, y, width, height) = parse_rectangle_info_from_filename(filename);

        let encoded = fs::read(path)?;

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

fn mvs_decoder_routine(updates: Vec<Update>, mut decoder: MvsDecoder, framebuffer: &mut Framebuffer) {
    for update in updates.into_iter() {
        let Update {
            encoded,
            x,
            y,
            width,
            height,
        } = update;

        if width == 0 && height == 0 {
            decoder.decode_quantization(&encoded).unwrap();
            continue;
        }

        let mut rectangle = ironvnc_graphics::ImgRegion::init(
            usize::from(x),
            usize::from(y),
            usize::from(width),
            usize::from(height),
            COLOR_DARK,
        );

        decoder
            .decode(&encoded, framebuffer, &mut rectangle)
            .expect("decoding failed");
        framebuffer
            .apply(&rectangle)
            .expect("failed to apply decoded rectangle");
    }
}

fn decoder_routine(updates: Vec<Update>, mut decoder: impl PixelsDecoder, framebuffer: &mut Framebuffer) {
    for update in updates.into_iter() {
        let Update {
            encoded,
            x,
            y,
            width,
            height,
        } = update;

        let mut rectangle = ironvnc_graphics::ImgRegion::init(
            usize::from(x),
            usize::from(y),
            usize::from(width),
            usize::from(height),
            COLOR_DARK,
        );

        decoder
            .decode(&encoded, framebuffer, &mut rectangle)
            .expect("decoding failed");
        framebuffer
            .apply(&rectangle)
            .expect("failed to apply decoded rectangle");
    }
}
