use ironvnc_graphics::{Framebuffer, Rectangle, COLOR_DARK};

pub struct MvsRegressionContext {
    pub width: usize,
    pub height: usize,
    pub framebuffer: Framebuffer,
    pub data: Vec<u8>,
    pub rectangle: Rectangle,
}

pub fn mvs_regressions() -> Vec<MvsRegressionContext> {
    vec![rectangle_out_of_framebuffer(), expand_ac_rice_low_panic()]
}

// Issue - https://github.com/Devolutions/IronVNC/issues/182.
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
        width: usize::from(width),
        height: usize::from(height),
        framebuffer: Framebuffer::new(0, 0, Vec::new()).unwrap(),
        data,
        rectangle: Rectangle::new(1, 1, width, height, vec![COLOR_DARK; usize::from(width * height)]).unwrap(),
    }
}

// Issue - https://github.com/Devolutions/IronVNC/issues/225.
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
        width: usize::from(width),
        height: usize::from(height),
        framebuffer: Framebuffer::new(width, height, vec![COLOR_DARK; usize::from(width * height)]).unwrap(),
        data,
        rectangle: Rectangle::new(0, 0, width, height, vec![COLOR_DARK; usize::from(width * height)]).unwrap(),
    }
}
