use ironvnc_graphics::{Framebuffer, ImgRegion, ImgVec, COLOR_DARK};

pub struct MvsRegressionContext {
    pub width: usize,
    pub height: usize,
    pub framebuffer: Framebuffer,
    pub data: Vec<u8>,
    pub rectangle: ImgRegion,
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
        width,
        height,
        framebuffer: Framebuffer::new(1, 1, COLOR_DARK),
        data,
        rectangle: ImgRegion::new(2, 2, ImgVec::new(vec![COLOR_DARK; width * height], width, height)),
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
        width,
        height,
        framebuffer: Framebuffer::new(width, height, COLOR_DARK),
        data,
        rectangle: ImgRegion::new(0, 0, ImgVec::new(vec![COLOR_DARK; width * height], width, height)),
    }
}

// Issue - https://github.com/Devolutions/IronVNC/issues/231
// The input make a tile lay out of Rectangle x and y range.
fn match_tile_id_lay_out_rectangle() -> MvsRegressionContext {
    let width = 1;
    let height = 4;
    let framebuffer = Framebuffer::from_pixels(ImgVec::new(vec![COLOR_DARK; width * height], width, height));

    let rectangle_width = 1;
    let rectangle_height = 3;
    let rectangle = ImgRegion::new(
        0,
        1,
        ImgVec::new(
            vec![COLOR_DARK; rectangle_height * rectangle_width],
            rectangle_width,
            rectangle_height,
        ),
    );

    let data = vec![
        1, 109, 118, 115, 44, 0, 255, 249, 0, 0, 0, 0, 0, 0, 162, 1, 0, 4, 1, 0, 0, 0, 0, 96, 0, 0, 0, 0, 1, 1, 0, 1,
        252, 3, 0, 0, 0, 0, 0, 0, 5, 64, 1, 0, 0, 0, 0, 162, 1, 0, 0, 96, 0, 4, 1, 0, 0, 0, 0, 0, 96, 0, 0, 0, 0, 0, 0,
        0, 0, 3, 0, 0, 0, 0, 162, 1, 0, 4, 1, 0, 0, 0, 0, 0, 1, 0, 4, 1, 0, 0, 0, 0, 0, 96, 4, 0, 0, 255, 0, 2, 1, 109,
        118, 115, 23, 65,
    ];

    MvsRegressionContext {
        width,
        height,
        framebuffer,
        data,
        rectangle,
    }
}
