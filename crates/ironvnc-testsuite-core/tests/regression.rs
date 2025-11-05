use ironard_mvs::MvsDecoder;
use ironvnc_graphics::PixelsDecoder as _;

#[test]
pub(crate) fn check_mvs_regressions() {
    use ironvnc_testsuite_core::ard::mvs_regressions_data::{MvsRegressionContext, mvs_regressions};

    for regression in mvs_regressions() {
        let MvsRegressionContext {
            region,
            mut framebuffer,
            data,
        } = regression;
        let mut decoder = MvsDecoder::new(framebuffer.width(), framebuffer.height()).unwrap();
        let _ = decoder.decode(&data, region, &mut framebuffer);
    }
}
