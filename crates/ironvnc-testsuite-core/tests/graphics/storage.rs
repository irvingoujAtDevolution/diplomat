use ironvnc_graphics::{Framebuffer, ImgVec, PixelLayout, RGB8};

#[test]
fn rgba_storage_exports_rgba_raw_and_rgb_view() {
    let framebuffer = Framebuffer::from_pixels(
        ImgVec::new(vec![RGB8::new(1, 2, 3), RGB8::new(4, 5, 6)], 2, 1),
        PixelLayout::Rgba,
    );

    assert_eq!(framebuffer.as_native_bytes(), &[1, 2, 3, 255, 4, 5, 6, 255]);
    assert_eq!(framebuffer.to_rgb_bytes(), vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(
        framebuffer.to_rgb_image().buf(),
        &[RGB8::new(1, 2, 3), RGB8::new(4, 5, 6)]
    );
}

#[test]
fn bgra_storage_exports_bgra_raw_and_rgb_view() {
    let framebuffer = Framebuffer::from_pixels(
        ImgVec::new(vec![RGB8::new(1, 2, 3), RGB8::new(4, 5, 6)], 2, 1),
        PixelLayout::Bgra,
    );

    assert_eq!(framebuffer.as_native_bytes(), &[3, 2, 1, 255, 6, 5, 4, 255]);
    assert_eq!(framebuffer.to_rgb_bytes(), vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(
        framebuffer.to_rgb_image().buf(),
        &[RGB8::new(1, 2, 3), RGB8::new(4, 5, 6)]
    );
}

#[test]
fn bgra_copy_sub_image_uses_native_bytes() {
    let framebuffer = Framebuffer::from_pixels(
        ImgVec::new(
            vec![
                RGB8::new(1, 2, 3),
                RGB8::new(4, 5, 6),
                RGB8::new(7, 8, 9),
                RGB8::new(10, 11, 12),
            ],
            2,
            2,
        ),
        PixelLayout::Bgra,
    );
    let mut out = [0; 8];

    framebuffer.copy_sub_image(1, 0, 1, 2, &mut out).unwrap();

    assert_eq!(out, [6, 5, 4, 255, 12, 11, 10, 255]);
}
