use ironvnc_graphics::{COLOR_DARK, Framebuffer, ImgVec, PixelLayout, Region};

pub struct MvsRegressionContext {
    pub region: Region,
    pub framebuffer: Framebuffer,
    pub data: Vec<u8>,
}

pub fn mvs_regressions() -> Vec<MvsRegressionContext> {
    vec![
        rectangle_out_of_framebuffer(),
        expand_ac_rice_low_panic(),
        match_tile_id_lay_out_rectangle(),
    ]
}

// Issue - https://github.com/Devolutions/IronVNC/issues/182
// MVS could panic on a tile normalization if Rectangle laid out of Framebuffer.
fn rectangle_out_of_framebuffer() -> MvsRegressionContext {
    let width = 26;
    let height = 1;

    let data = vec![
        0, 0, 0, 0, 0, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 102, 102, 102, 102,
        102, 102, 102, 0, 0, 7, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 0, 102, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 255, 255, 255, 255,
        255, 255, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];

    MvsRegressionContext {
        region: Region {
            left: 2,
            top: 2,
            width,
            height,
        },
        framebuffer: Framebuffer::new(1, 1, PixelLayout::Rgba, COLOR_DARK),
        data,
    }
}

// Issue - https://github.com/Devolutions/IronVNC/issues/225
// The input data could trigger unconditional unwrap on expand_ac_rice_low function.
fn expand_ac_rice_low_panic() -> MvsRegressionContext {
    let width = 26;
    let height = 1;

    let data = vec![
        0, 0, 0, 0, 0, 212, 209, 44, 255, 255, 255, 213, 255, 255, 255, 255, 255, 255, 255, 248, 248, 248, 248, 248,
        248, 248, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 44, 44, 44, 255, 255, 255, 213, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 245, 7, 0, 0,
        255, 255, 255, 255, 255, 255, 141, 56, 0, 0, 0, 1, 0, 26, 0, 1, 1, 0, 1, 0, 4, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 36, 44, 44, 44, 44, 31, 44,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 255, 255, 255, 255, 255, 255,
        255, 62, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 44, 255, 255, 255, 255, 255, 255,
        255, 65, 255, 255, 255, 255, 255, 255, 255, 255, 141, 50, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 62, 0, 0, 0, 0, 0, 0, 255, 255, 255, 0, 255,
    ];

    MvsRegressionContext {
        region: Region {
            left: 0,
            top: 0,
            width,
            height,
        },
        framebuffer: Framebuffer::new(width, height, PixelLayout::Rgba, COLOR_DARK),
        data,
    }
}

// Issue - https://github.com/Devolutions/IronVNC/issues/231
// The input make a tile lay out of Rectangle x and y range.
fn match_tile_id_lay_out_rectangle() -> MvsRegressionContext {
    let width = 1;
    let height = 4;
    let framebuffer = Framebuffer::from_pixels(
        ImgVec::new(vec![COLOR_DARK; width * height], width, height),
        PixelLayout::Rgba,
    );

    let data = vec![
        1, 109, 118, 115, 44, 0, 255, 249, 0, 0, 0, 0, 0, 0, 162, 1, 0, 4, 1, 0, 0, 0, 0, 96, 0, 0, 0, 0, 1, 1, 0, 1,
        252, 3, 0, 0, 0, 0, 0, 0, 5, 64, 1, 0, 0, 0, 0, 162, 1, 0, 0, 96, 0, 4, 1, 0, 0, 0, 0, 0, 96, 0, 0, 0, 0, 0, 0,
        0, 0, 3, 0, 0, 0, 0, 162, 1, 0, 4, 1, 0, 0, 0, 0, 0, 1, 0, 4, 1, 0, 0, 0, 0, 0, 96, 4, 0, 0, 255, 0, 2, 1, 109,
        118, 115, 23, 65,
    ];

    MvsRegressionContext {
        region: Region {
            left: 0,
            top: 1,
            width: 1,
            height: 3,
        },
        framebuffer,
        data,
    }
}
