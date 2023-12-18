use ironard_mvs::MvsDecoder;
use ironvnc_graphics::PixelsDecoder;

#[test]
pub fn check_mvs_regressions() {
    use ironvnc_testsuite_core::ard::mvs_regressions_data::{mvs_regressions, MvsRegressionContext};

    for regression in mvs_regressions() {
        let MvsRegressionContext {
            width,
            height,
            framebuffer,
            mut rectangle,
            data,
        } = regression;
        let mut decoder = MvsDecoder::new(width, height).unwrap();
        let _ = decoder.decode(&data, &framebuffer, &mut rectangle);
    }
}
