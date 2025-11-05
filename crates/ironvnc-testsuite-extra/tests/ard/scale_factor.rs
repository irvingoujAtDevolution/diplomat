use core::ops::Index as _;

use ironard_impl::ArdSetDisplayAction;
use ironard_pdu::{ArdCursorPosition, ArdDisplay2, ArdDisplayInfo2, ArdSetServerScaling};
use ironvnc_core::{Encoding as _, PixelFormat, RectangleHeader, WriteBuf, assert_float_eq};
use ironvnc_session::ResolutionQuality;

use crate::ard::ArdSessionBuilder;
use crate::common::{assert_encoded_expected_message, session_digest_framebuffer_update, session_perform_action};

#[test]
fn resolution_quality_high_implies_full_resolution() {
    let width = 1600;
    let height = 1200;
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::High)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1200,
            backing_right: 1600,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 1.0;
    assert_encoded_expected_message(
        ArdSetServerScaling {
            scaling_factor: expected_scaling_factor,
        },
        &mut out,
    );
    let _ = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
}

#[test]
fn resolution_quality_high_scale_factor_2_screens() {
    let width = 3840;
    let height = 1080;
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::High)
        .with_width(width)
        .with_height(height)
        .build();

    let server_displays = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 2880,
        global_display_height: 1080,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![
            ArdDisplay2 {
                backing_scale_factor: 1.0,
                scale_factor: 1.0,
                id: 1,
                top: 0,
                left: 0,
                bottom: 1080,
                right: 1920,
                backing_top: 0,
                backing_left: 0,
                backing_bottom: 1080,
                backing_right: 1920,
                flags: 0x01,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
            ArdDisplay2 {
                backing_scale_factor: 2.0,
                scale_factor: 1.0,
                id: 2,
                top: 0,
                left: 1920,
                bottom: 540,
                right: 2880,
                backing_top: 0,
                backing_left: 1920,
                backing_bottom: 1080,
                backing_right: 3840,
                flags: 0x0,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
        ],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_displays.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scale_factor = 1.0;
    assert_encoded_expected_message(
        ArdSetServerScaling {
            scaling_factor: expected_scale_factor,
        },
        &mut out,
    );

    let set_scaling_response = server_displays.clone();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        set_scaling_response.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_float_eq!(session.ctx().displays.index(&0).scale_factor, expected_scale_factor);
    assert_float_eq!(session.ctx().displays.index(&1).scale_factor, expected_scale_factor);
    assert_float_eq!(session.ctx().displays.index(&2).scale_factor, expected_scale_factor);

    out.clear();

    // Set the display with scale factor 0.5.
    let (ready_to_process, _) = session_perform_action(
        &mut session,
        ArdSetDisplayAction { display_id: 2 },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_displays.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let _ = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_displays.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_float_eq!(session.ctx().displays.index(&0).scale_factor, expected_scale_factor);
    assert_float_eq!(session.ctx().displays.index(&1).scale_factor, expected_scale_factor);
    assert_float_eq!(session.ctx().displays.index(&2).scale_factor, expected_scale_factor);
}

#[test]
fn resolution_quality_high_implies_full_resolution_after_resize() {
    let width = 1600;
    let height = 1200;
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::High)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1200,
            backing_right: 1600,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 1.0;
    assert_encoded_expected_message(
        ArdSetServerScaling {
            scaling_factor: expected_scaling_factor,
        },
        &mut out,
    );

    let set_scaling_response = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: 1600,
        global_backing_height: 1200,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1200,
            backing_right: 1600,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        set_scaling_response,
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);

    out.clear();

    // Resize comes next
    let resize_message = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 840,
        global_display_height: 525,
        global_backing_width: 1680,
        global_backing_height: 1050,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 0.5,
            id: 1,
            top: 0,
            left: 0,
            bottom: 525,
            right: 840,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1050,
            backing_right: 1680,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        resize_message.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        resize_message,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Since FramebufferOp is applied only in the next message,
    // we need to digest any message to the session to get framebuffer resized.
    let _ = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);

    assert_eq!(session.ctx_mut().current_display_mut().width, 1680);
    assert_eq!(session.ctx_mut().current_display_mut().height, 1050);
}

#[test]
fn resolution_quality_high_implies_full_resolution_going_from_full_hd_to_high_dpi_resolution() {
    let width = 1920;
    let height = 1080;
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::High)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: width,
        global_display_height: height,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 1.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: height,
            right: width,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: height,
            backing_right: width,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Since FramebufferOp is applied only in the next message,
    // we need to digest any message to the session to get framebuffer resized.
    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 1.0;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, usize::from(width));
    assert_eq!(session.ctx().current_display().height, usize::from(height));
    out.clear();

    // Resize comes next
    let resize_message = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 840,
        global_display_height: 525,
        global_backing_width: 1680,
        global_backing_height: 1050,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 0.5,
            id: 1,
            top: 0,
            left: 0,
            bottom: 525,
            right: 840,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1050,
            backing_right: 1680,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        resize_message.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        resize_message,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Since FramebufferOp is applied only in the next message,
    // we need to digest any message to the session to get framebuffer resized.
    let _ = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx_mut().current_display_mut().width, 1680);
    assert_eq!(session.ctx_mut().current_display_mut().height, 1050);
}

#[test]
fn resolution_quality_high_implies_full_resolution_going_from_high_dpi_resolution_to_full_hd() {
    let width = 1600;
    let height = 1200;
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::High)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1200,
            backing_right: 1600,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 1.0;
    assert_encoded_expected_message(
        ArdSetServerScaling {
            scaling_factor: expected_scaling_factor,
        },
        &mut out,
    );

    let set_scaling_response = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: 1600,
        global_backing_height: 1200,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1200,
            backing_right: 1600,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        set_scaling_response,
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);

    out.clear();

    // Resize comes next
    let width = 1920;
    let height = 1080;

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: width,
        global_display_height: height,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 1.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: height,
            right: width,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: height,
            backing_right: width,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Since FramebufferOp is applied only in the next message,
    // we need to digest any message to the session to get framebuffer resized.
    let _ = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 1.0;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, usize::from(width));
    assert_eq!(session.ctx().current_display().height, usize::from(height));
}

#[test]
fn resolution_quality_low_implies_scaled_resolution() {
    let width = 1600;
    let height = 1200;
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::Low)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1200,
            backing_right: 1600,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 0.5;
    assert_encoded_expected_message(
        ArdSetServerScaling {
            scaling_factor: expected_scaling_factor,
        },
        &mut out,
    );

    let set_scaling_response = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: 800,
        global_backing_height: 600,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 600,
            backing_right: 800,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let _ = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        set_scaling_response,
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
}

#[test]
fn resolution_quality_low_implies_scaled_resolution_after_resize() {
    let width = 1600;
    let height = 1200;
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::Low)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1200,
            backing_right: 1600,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 0.5;
    assert_encoded_expected_message(
        ArdSetServerScaling {
            scaling_factor: expected_scaling_factor,
        },
        &mut out,
    );

    let set_scaling_response = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 800,
        global_display_height: 600,
        global_backing_width: 800,
        global_backing_height: 600,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: 600,
            right: 800,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 600,
            backing_right: 800,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        set_scaling_response,
        ready_to_process,
        &mut out,
    )
    .unwrap();
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);

    let resize_message = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 840,
        global_display_height: 525,
        global_backing_width: 840,
        global_backing_height: 525,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 0.5,
            id: 1,
            top: 0,
            left: 0,
            bottom: 525,
            right: 840,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 525,
            backing_right: 840,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        resize_message,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let resize_message = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 840,
        global_display_height: 525,
        global_backing_width: 840,
        global_backing_height: 525,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 0.5,
            id: 1,
            top: 0,
            left: 0,
            bottom: 525,
            right: 840,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 525,
            backing_right: 840,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        resize_message,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let set_scaling_response = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 840,
        global_display_height: 525,
        global_backing_width: 840,
        global_backing_height: 525,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 0.5,
            id: 1,
            top: 0,
            left: 0,
            bottom: 525,
            right: 840,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 840,
            backing_right: 525,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let _ = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        set_scaling_response,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx_mut().current_display_mut().width, 840);
    assert_eq!(session.ctx_mut().current_display_mut().height, 525);
}

#[test]
fn resolution_quality_low_implies_scaled_resolution_going_from_full_hd_to_high_dpi_resolution() {
    let width = 1920;
    let height = 1080;
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::Low)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: width,
        global_display_height: height,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 1.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: height,
            right: width,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: height,
            backing_right: width,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Since FramebufferOp is applied only in the next message,
    // we need to digest any message to the session to get framebuffer resized.
    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 1.0;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, usize::from(width));
    assert_eq!(session.ctx().current_display().height, usize::from(height));

    let new_width = 1024;
    let new_height = 576;
    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: new_width,
        global_display_height: new_height,
        global_backing_width: 2048,
        global_backing_height: 1152,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: new_height,
            right: new_width,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1152,
            backing_right: 2048,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let _ = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 0.5;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, usize::from(new_width));
    assert_eq!(session.ctx().current_display().height, usize::from(new_height));
}

#[test]
fn resolution_quality_low_doesnt_imply_scaled_resolution_going_from_high_dpi_to_full_hd_resolution() {
    let width = 1024;
    let height = 576;
    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::Low)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: width,
        global_display_height: height,
        global_backing_width: 2048,
        global_backing_height: 1152,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 2.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: height,
            right: width,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: 1152,
            backing_right: 2048,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 0.5;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, usize::from(width));
    assert_eq!(session.ctx().current_display().height, usize::from(height));

    let width = 1920;
    let height = 1080;
    let resize_message = ArdDisplayInfo2 {
        version: 3,
        global_display_width: width,
        global_display_height: height,
        global_backing_width: width,
        global_backing_height: height,
        id: 0,
        flags: 0x06,
        displays: vec![ArdDisplay2 {
            backing_scale_factor: 1.0,
            scale_factor: 1.0,
            id: 1,
            top: 0,
            left: 0,
            bottom: height,
            right: width,
            backing_top: 0,
            backing_left: 0,
            backing_bottom: height,
            backing_right: width,
            flags: 0x01,
            pixel_format: PixelFormat::BPP32_COMMON,
        }],
    };

    let mut out = WriteBuf::new();
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        resize_message.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        resize_message.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let _ = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 1.0;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, usize::from(width));
    assert_eq!(session.ctx().current_display().height, usize::from(height));
}

#[test]
fn resolution_quality_low_imply_scaled_resolution_when_global_screen() {
    let mut out = WriteBuf::new();
    let width = 3728;
    let height = 1152;
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::Low)
        .with_width(width)
        .with_height(height)
        .build();

    let server_screens_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 2704,
        global_display_height: 1050,
        global_backing_width: 3728,
        global_backing_height: 1152,
        id: 0,
        flags: 0x06,
        displays: vec![
            ArdDisplay2 {
                backing_scale_factor: 2.0,
                scale_factor: 1.0,
                id: 1,
                top: 0,
                left: 0,
                bottom: 576,
                right: 1024,
                backing_top: 0,
                backing_left: 0,
                backing_bottom: 1152,
                backing_right: 2048,
                flags: 0x01,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
            ArdDisplay2 {
                backing_scale_factor: 1.0,
                scale_factor: 1.0,
                id: 2,
                top: 0,
                left: 1024,
                bottom: 1050,
                right: 2704,
                backing_top: 0,
                backing_left: 2048,
                backing_bottom: 1050,
                backing_right: 3728,
                flags: 0x00,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
        ],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        server_screens_configuration,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let response = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 2704,
        global_display_height: 1050,
        global_backing_width: 1864,
        global_backing_height: 576,
        id: 0,
        flags: 0x06,
        displays: vec![
            ArdDisplay2 {
                backing_scale_factor: 2.0,
                scale_factor: 0.5,
                id: 1,
                top: 0,
                left: 0,
                bottom: 576,
                right: 1024,
                backing_top: 0,
                backing_left: 0,
                backing_bottom: 576,
                backing_right: 1024,
                flags: 0x01,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
            ArdDisplay2 {
                backing_scale_factor: 1.0,
                scale_factor: 0.5,
                id: 2,
                top: 0,
                left: 1024,
                bottom: 1050,
                right: 2704,
                backing_top: 0,
                backing_left: 1024,
                backing_bottom: 525,
                backing_right: 1864,
                flags: 0x00,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
        ],
    };

    let (ready_to_process, _) =
        session_digest_framebuffer_update(&mut session, rectangle_header, response, ready_to_process, &mut out)
            .unwrap();

    let _ = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 0.5;
    let width = 1864;
    let height = 576;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, width);
    assert_eq!(session.ctx().current_display().height, height);
}

#[test]
fn resolution_quality_low_imply_scaled_resolution_when_switching_from_high_dpi_screen_to_global_screen() {
    let mut out = WriteBuf::new();
    let width = 3728;
    let height = 1152;
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: ArdDisplayInfo2::ID,
    };
    let (mut session, ready_to_process) = ArdSessionBuilder::new()
        .with_resolution_quality(ResolutionQuality::Low)
        .with_width(width)
        .with_height(height)
        .build();

    let global_screen_configuration = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 1864,
        global_display_height: 576,
        global_backing_width: 3728,
        global_backing_height: 1152,
        id: 0,
        flags: 0x06,
        displays: vec![
            ArdDisplay2 {
                backing_scale_factor: 2.0,
                scale_factor: 1.0,
                id: 1,
                top: 0,
                left: 0,
                bottom: 576,
                right: 1024,
                backing_top: 0,
                backing_left: 0,
                backing_bottom: 1152,
                backing_right: 2048,
                flags: 0x01,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
            ArdDisplay2 {
                backing_scale_factor: 1.0,
                scale_factor: 1.0,
                id: 2,
                top: 0,
                left: 1024,
                bottom: 525,
                right: 1864,
                backing_top: 0,
                backing_left: 2048,
                backing_bottom: 1050,
                backing_right: 3728,
                flags: 0x00,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
        ],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        global_screen_configuration.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let global_screen_response = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 2704,
        global_display_height: 1050,
        global_backing_width: 1864,
        global_backing_height: 576,
        id: 0,
        flags: 0x06,
        displays: vec![
            ArdDisplay2 {
                backing_scale_factor: 2.0,
                scale_factor: 0.5,
                id: 1,
                top: 0,
                left: 0,
                bottom: 576,
                right: 1024,
                backing_top: 0,
                backing_left: 0,
                backing_bottom: 576,
                backing_right: 1024,
                flags: 0x01,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
            ArdDisplay2 {
                backing_scale_factor: 1.0,
                scale_factor: 0.5,
                id: 2,
                top: 0,
                left: 1024,
                bottom: 1050,
                right: 1864,
                backing_top: 0,
                backing_left: 1024,
                backing_bottom: 525,
                backing_right: 1864,
                flags: 0x00,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
        ],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        global_screen_response.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width,
            height,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 0.5;
    let width = 1864;
    let height = 576;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, width);
    assert_eq!(session.ctx().current_display().height, height);

    // Switch to the first display
    let (ready_to_process, _) = session_perform_action(
        &mut session,
        ArdSetDisplayAction { display_id: 1 },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let display_info2 = ArdDisplayInfo2 {
        version: 3,
        global_display_width: 1864,
        global_display_height: 576,
        global_backing_width: 1024,
        global_backing_height: 576,
        id: 0,
        flags: 0x06,
        displays: vec![
            ArdDisplay2 {
                backing_scale_factor: 2.0,
                scale_factor: 0.5,
                id: 1,
                top: 0,
                left: 0,
                bottom: 576,
                right: 1024,
                backing_top: 0,
                backing_left: 0,
                backing_bottom: 576,
                backing_right: 1024,
                flags: 0x01,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
            ArdDisplay2 {
                backing_scale_factor: 1.0,
                scale_factor: 0.5,
                id: 2,
                top: 0,
                left: 1024,
                bottom: 525,
                right: 1864,
                backing_top: 0,
                backing_left: 1024,
                backing_bottom: 525,
                backing_right: 1864,
                flags: 0x00,
                pixel_format: PixelFormat::BPP32_COMMON,
            },
        ],
    };

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        display_info2.clone(),
        ready_to_process,
        &mut out,
    )
    .unwrap();
    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        display_info2,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 0.5;
    let width = 1024;
    let height = 576;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, width);
    assert_eq!(session.ctx().current_display().height, height);

    // Switch back to the global screen
    let (ready_to_process, _) = session_perform_action(
        &mut session,
        ArdSetDisplayAction { display_id: 0 },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        global_screen_configuration,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let (ready_to_process, _) = session_digest_framebuffer_update(
        &mut session,
        rectangle_header,
        global_screen_response,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let _ = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: ArdCursorPosition::ID,
        },
        ArdCursorPosition {},
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_scaling_factor = 0.5;
    let width = 1864;
    let height = 576;
    assert_float_eq!(session.ctx().current_display().scale_factor, expected_scaling_factor);
    assert_eq!(session.ctx().current_display().width, width);
    assert_eq!(session.ctx().current_display().height, height);
}
