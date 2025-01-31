use std::{fs, io};

use ironard_mvs::MvsDecoder;
use ironvnc_core::PixelFormat;
use ironvnc_graphics::{Framebuffer, PixelsDecoder, COLOR_DARK};
use ironvnc_rfbext_impl::{TightDecoder, ZlibDecoder};
use ironvnc_rfc6143_impl::raw::RawDecoder;

pub const MVS_CODEC_NAME: &str = "mvs";
pub const ZLIB_CODEC_NAME: &str = "zlib";
pub const TIGHT_CODEC_NAME: &str = "tight";

pub const ALLOWED_CODECS: [&str; 3] = [ZLIB_CODEC_NAME, MVS_CODEC_NAME, TIGHT_CODEC_NAME];

pub struct Update {
    pub encoded: Vec<u8>,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

pub fn decoder_from_codec(
    codec: &str,
    width: usize,
    height: usize,
    pixel_format: PixelFormat,
) -> Box<dyn PixelsDecoder> {
    if !ALLOWED_CODECS.contains(&codec) {
        panic!("Unknown codec: {}. Expected any of {ALLOWED_CODECS:?}", codec);
    }

    if codec == MVS_CODEC_NAME {
        Box::new(MvsDecoder::new(width, height).expect("MvsDecoder"))
    } else if codec == TIGHT_CODEC_NAME {
        Box::new(TightDecoder::new(pixel_format).expect("TightDecoder"))
    } else {
        Box::new(ZlibDecoder::new(
            RawDecoder::new(PixelFormat::BPP32_COMMON).expect("RawDecoder"),
        ))
    }
}

pub fn prepare_zlib(
    updates_folder: &str,
    width: usize,
    height: usize,
    pixel_format: PixelFormat,
) -> (Vec<Update>, Framebuffer, Box<ZlibDecoder>) {
    let updates = load_updates_from_dir(updates_folder).expect("failed to load updates from the specified folder");

    let framebuffer = Framebuffer::new(width, height, COLOR_DARK);

    let decoder = Box::new(ZlibDecoder::new(RawDecoder::new(pixel_format).expect("RawDecoder")));

    (updates, framebuffer, decoder)
}

pub fn prepare(
    codec: &str,
    updates_folder: &str,
    width: usize,
    height: usize,
    pixel_format: PixelFormat,
) -> (Vec<Update>, Framebuffer, Box<dyn PixelsDecoder>) {
    let updates = load_updates_from_dir(updates_folder).expect("failed to load updates from the specified folder");

    let framebuffer = Framebuffer::new(width, height, COLOR_DARK);

    let decoder = decoder_from_codec(codec, width, height, pixel_format);
    (updates, framebuffer, decoder)
}

// Naming format - <frame-id>-<x>-<y>-<width>-<height>.bin
pub fn parse_rectangle_info_from_filename(filename: &str) -> (u16, u16, u16, u16) {
    let mut splitted = filename.split('-');
    let _frame_id = splitted.next().unwrap();

    let x = splitted.next().unwrap().parse::<u16>().unwrap();
    let y = splitted.next().unwrap().parse::<u16>().unwrap();

    let width = splitted.next().unwrap().parse::<u16>().unwrap();
    let height = splitted.next().unwrap().parse::<u16>().unwrap();

    (x, y, width, height)
}

pub fn load_updates_from_dir(path: &str) -> io::Result<Vec<Update>> {
    let mut entries = fs::read_dir(path)?
        .map(|res| res.map(|e| e.path()))
        .collect::<Result<Vec<_>, io::Error>>()?;

    // The order in which `read_dir` returns entries is not guaranteed. If reproducible
    // ordering is required, the entries should be explicitly sorted.
    entries.sort_by_key(|path| {
        let file_name = path.file_name().unwrap().to_str().unwrap();
        let mut splitted = file_name.split('-');
        let frame_id = splitted.next().unwrap();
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

pub fn decode_routine<D: PixelsDecoder + ?Sized>(
    updates: &[Update],
    decoder: &mut Box<D>,
    framebuffer: &mut Framebuffer,
) {
    for update in updates.iter() {
        let Update {
            encoded,
            x,
            y,
            width,
            height,
        } = update;

        let region = ironvnc_graphics::Region {
            left: usize::from(*x),
            top: usize::from(*y),
            width: usize::from(*width),
            height: usize::from(*height),
        };

        decoder.decode(encoded, region, framebuffer).expect("decoding failed");
    }
}
