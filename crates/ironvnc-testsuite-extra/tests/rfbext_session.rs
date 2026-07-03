use core::fmt::Debug;

use ironvnc_core::{Encoding as _, PixelFormat, RectangleHeader, VncSlice, VncStr, WriteBuf, define_encoding_set};
use ironvnc_graphics::{RGB8, Region};
use ironvnc_rfbext_impl::RfbextPreset;
use ironvnc_rfbext_pdu::continuous_updates::{ContinuousUpdates, EnableContinuousUpdates, EndOfContinuousUpdates};
use ironvnc_rfbext_pdu::copy_rect::CopyRect;
use ironvnc_rfbext_pdu::desktop_name::DesktopName;
use ironvnc_rfbext_pdu::fence::{Fence, FenceFlags};
use ironvnc_rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize, Screen, SetDesktopSize};
use ironvnc_rfc6143_pdu::client::FramebufferUpdateRequest;
use ironvnc_rfc6143_pdu::initialisation::Rfc6143OwnedServerInit;
use ironvnc_session::{PixelLayout, ReadyToProcess, Session, SessionEvent, SetDesktopSizeAction};

use crate::common::{
    assert_encoded_expected_message, session_digest_framebuffer_update, session_input_message, session_perform_action,
};

pub(crate) fn rfbext_session_bootstrap(width: u16, height: u16) -> (Session, ReadyToProcess) {
    define_encoding_set! {
        pub struct RfbExtEncodingSet => enum RfbExtEncoding {
            ExtendedDesktopSize,
            DesktopSize,
            ContinuousUpdates,
            Fence,
            CopyRect,
            DesktopName,
        }
    }

    let (mut session, must_poll) = Session::builder(
        Box::new(Rfc6143OwnedServerInit {
            framebuffer_width: width,
            framebuffer_height: height,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
        }),
        PixelLayout::Rgba,
    )
    .with_encoding_set(RfbExtEncodingSet)
    .with_preset(RfbextPreset)
    .build()
    .expect("SessionBuilder::build shouldn't fail with valid parameters");

    let mut out = WriteBuf::new();

    // Skip two first callbacks, since they are not related to rfbext.
    session.pop_event(&must_poll);
    session.pop_event(&must_poll);

    // Ensure that callbacks events that register handlers for Hextile, Tight and TightPng encodings are enqueued.
    while let Some(event) = session.pop_event(&must_poll) {
        if let SessionEvent::Callback(callback) = event {
            callback.call(&mut session, &mut out).unwrap()
        }
    }

    let ready_to_process = session.poll_end(must_poll);
    (session, ready_to_process)
}

#[test]
fn copy_rect_encoding() {
    let width = 5;
    let height = 5;
    let (mut session, ready_to_process) = rfbext_session_bootstrap(width, height);
    let session_events;
    let mut out = WriteBuf::new();

    let src_left = 0;
    let src_top = 0;
    let src_width = 2u16;
    let src_height = 2u16;

    let dst_top = 0;
    let dst_left = 3;
    let dst_width = 2;
    let dst_height = 2;

    let filled_color = RGB8::new(0, 255, 0);

    // Fill the 2x2 square with a green color.
    session.ctx_mut().framebuffer.fill_region_with_pixel(
        filled_color,
        Region {
            left: usize::from(src_left),
            top: usize::from(src_top),
            width: usize::from(src_width),
            height: usize::from(src_height),
        },
    );

    let copy_rect = CopyRect {
        src_x_position: src_left,
        src_y_position: src_top,
    };

    let rectangle_header = RectangleHeader {
        x_position: dst_left,
        y_position: dst_top,
        width: dst_width,
        height: dst_height,
        encoding_type: CopyRect::ID,
    };

    (_, session_events) =
        session_digest_framebuffer_update(&mut session, rectangle_header, copy_rect, ready_to_process, &mut out)
            .unwrap();

    // Ensure that source and destination rectangles are the same.
    assert_eq!(
        session.ctx().framebuffer.to_owned_sub_image(
            usize::from(src_left),
            usize::from(src_top),
            usize::from(src_width),
            usize::from(src_height)
        ),
        session.ctx().framebuffer.to_owned_sub_image(
            usize::from(dst_left),
            usize::from(dst_top),
            usize::from(dst_width),
            usize::from(dst_height)
        )
    );

    assert_eq!(
        SessionEvent::FramebufferUpdated {
            top: dst_top,
            left: dst_left,
            width: dst_width,
            height: dst_height,
        },
        session_events[0]
    );
}

#[test]
fn extended_desktop_size_pseudo_encoding() {
    let width = 1;
    let height = 1;
    let (mut session, mut ready_to_process) = rfbext_session_bootstrap(width, height);
    let mut session_events;
    let mut out = WriteBuf::new();

    let mut new_width = 100;
    let mut new_height = 100;

    {
        let ext_desktop_size = ExtendedDesktopSize {
            screens: vec![Screen {
                id: 0,
                x_pos: 0,
                y_pos: 0,
                width: new_width,
                height: new_height,
                flags: 0,
            }],
        };

        let rectangle_header = RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: new_width,
            height: new_height,
            encoding_type: ExtendedDesktopSize::ID,
        };

        (ready_to_process, session_events) = session_digest_framebuffer_update(
            &mut session,
            rectangle_header,
            ext_desktop_size,
            ready_to_process,
            &mut out,
        )
        .unwrap();
    }

    // Since we don't have previous screen config, client must trigger FramebufferSetResizing event
    assert_eq!(
        SessionEvent::FramebufferSetResizing { enabled: true },
        session_events[0]
    );

    assert_eq!(
        SessionEvent::FramebufferResized {
            width: usize::from(new_width),
            height: usize::from(new_height)
        },
        session_events[1]
    );
    assert_eq!(session.ctx().framebuffer.width(), usize::from(new_width));
    assert_eq!(session.ctx().framebuffer.height(), usize::from(new_height));

    let expected_message = FramebufferUpdateRequest {
        incremental: true,
        x_position: 0,
        y_position: 0,
        width: new_width,
        height: new_height,
    };
    assert_encoded_expected_message(expected_message, &mut out);

    session.ctx_mut().continuous_updates = true;
    new_width = 200;
    new_height = 100;

    {
        let ext_desktop_size = ExtendedDesktopSize {
            screens: vec![Screen {
                id: 0,
                x_pos: 0,
                y_pos: 0,
                width: new_width,
                height: new_height,
                flags: 0,
            }],
        };

        let rectangle_header = RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: new_width,
            height: new_height,
            encoding_type: ExtendedDesktopSize::ID,
        };

        (_, session_events) = session_digest_framebuffer_update(
            &mut session,
            rectangle_header,
            ext_desktop_size,
            ready_to_process,
            &mut out,
        )
        .unwrap();
    }

    assert_eq!(
        SessionEvent::FramebufferResized {
            width: usize::from(new_width),
            height: usize::from(new_height)
        },
        session_events[0]
    );
    assert_eq!(session.ctx().framebuffer.width(), usize::from(new_width));
    assert_eq!(session.ctx().framebuffer.height(), usize::from(new_height));

    // Continuous updates are enabled, so we need to re-enable it.
    let expected_message = EnableContinuousUpdates {
        enable_flag: true,
        x_position: 0,
        y_position: 0,
        width: new_width,
        height: new_height,
    };
    assert_encoded_expected_message(expected_message, &mut out);
}

#[test]
fn desktop_size_pseudo_encoding() {
    let width = 1;
    let height = 1;
    let (mut session, ready_to_process) = rfbext_session_bootstrap(width, height);
    let session_events;
    let mut out = WriteBuf::new();

    let new_width = 100;
    let new_height = 100;

    let desktop_size = DesktopSize;

    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: new_width,
        height: new_height,
        encoding_type: DesktopSize::ID,
    };

    (_, session_events) =
        session_digest_framebuffer_update(&mut session, rectangle_header, desktop_size, ready_to_process, &mut out)
            .unwrap();

    assert_eq!(
        SessionEvent::FramebufferResized {
            width: usize::from(new_width),
            height: usize::from(new_height)
        },
        session_events[0]
    );
    assert_eq!(session.ctx().framebuffer.width(), usize::from(new_width));
    assert_eq!(session.ctx().framebuffer.height(), usize::from(new_height));

    let expected_message = FramebufferUpdateRequest {
        incremental: true,
        x_position: 0,
        y_position: 0,
        width: new_width,
        height: new_height,
    };
    assert_encoded_expected_message(expected_message, &mut out);
}

#[test]
fn desktop_name_pseudo_encoding() {
    let width = 20;
    let height = 100;
    let (mut session, ready_to_process) = rfbext_session_bootstrap(width, height);
    let mut out = WriteBuf::new();

    let new_name = VncStr::from("UpdatedName");

    let desktop_name = DesktopName { name: new_name.clone() };
    let rectangle_header = RectangleHeader {
        x_position: 0,
        y_position: 0,
        width: 0,
        height: 0,
        encoding_type: DesktopName::ID,
    };

    session_digest_framebuffer_update(&mut session, rectangle_header, desktop_name, ready_to_process, &mut out)
        .unwrap();

    assert_eq!(session.ctx().server_name, new_name);
}

#[test]
fn set_desktop_size_action_with_screen_config() {
    let width = 100;
    let height = 100;
    let (mut session, mut ready_to_process) = rfbext_session_bootstrap(width, height);
    let session_events;
    let mut out = WriteBuf::new();

    let mut new_width = 200;
    let mut new_height = 100;

    {
        let ext_desktop_size = ExtendedDesktopSize {
            screens: vec![Screen {
                id: 0,
                x_pos: 0,
                y_pos: 0,
                width: new_width,
                height: new_height,
                flags: 0,
            }],
        };

        let rectangle_header = RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: new_width,
            height: new_height,
            encoding_type: ExtendedDesktopSize::ID,
        };

        (ready_to_process, session_events) = session_digest_framebuffer_update(
            &mut session,
            rectangle_header,
            ext_desktop_size,
            ready_to_process,
            &mut out,
        )
        .unwrap();
    }

    // Since we don't have previous screen config, client must trigger FramebufferSetResizing event
    assert_eq!(
        SessionEvent::FramebufferSetResizing { enabled: true },
        session_events[0]
    );

    assert_eq!(
        SessionEvent::FramebufferResized {
            width: usize::from(new_width),
            height: usize::from(new_height)
        },
        session_events[1]
    );
    assert_eq!(session.ctx().framebuffer.width(), usize::from(new_width));
    assert_eq!(session.ctx().framebuffer.height(), usize::from(new_height));

    let expected_message = FramebufferUpdateRequest {
        incremental: true,
        x_position: 0,
        y_position: 0,
        width: new_width,
        height: new_height,
    };
    assert_encoded_expected_message(expected_message, &mut out);

    new_width = 200;
    new_height = 300;
    session_perform_action(
        &mut session,
        SetDesktopSizeAction {
            width: new_width,
            height: new_height,
            flags: 0,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_message = SetDesktopSize {
        width: new_width,
        height: new_height,
        screens: vec![Screen {
            id: 0,
            x_pos: 0,
            y_pos: 0,
            width: new_width,
            height: new_height,
            flags: 0,
        }],
    };
    assert_encoded_expected_message(expected_message, &mut out);
}

#[test]
fn set_desktop_size_action_without_extended_desktop_size_before() {
    let width = 100;
    let height = 100;
    let (mut session, ready_to_process) = rfbext_session_bootstrap(width, height);
    let session_events;
    let mut out = WriteBuf::new();

    let new_width = 200;
    let new_height = 300;
    (_, session_events) = session_perform_action(
        &mut session,
        SetDesktopSizeAction {
            width: new_width,
            height: new_height,
            flags: 0,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // If no ExtendedDesktopSize rectangle was received, that means we can’t send
    // SetDesktopSize messages to the server.
    // So, we check if the client reverts to the old resolution.
    assert_eq!(
        SessionEvent::FramebufferResized {
            width: usize::from(width),
            height: usize::from(height),
        },
        session_events[0]
    );
}

#[test]
fn set_desktop_size_action_if_requested_size_is_the_same_does_nothing() {
    let width = 100;
    let height = 100;
    let (mut session, ready_to_process) = rfbext_session_bootstrap(width, height);
    let session_events;
    let mut out = WriteBuf::new();

    let new_width = 100;
    let new_height = 100;
    (_, session_events) = session_perform_action(
        &mut session,
        SetDesktopSizeAction {
            width: new_width,
            height: new_height,
            flags: 0,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert!(session_events.is_empty());
    assert!(out.filled().is_empty());
}

#[test]
fn end_of_continuous_updates() {
    let width = 100;
    let height = 100;
    let (mut session, mut ready_to_process) = rfbext_session_bootstrap(width, height);
    let mut out = WriteBuf::new();

    // First message indicates that server the extensions is supported.
    (ready_to_process, _) =
        session_input_message(&mut session, EndOfContinuousUpdates, ready_to_process, &mut out).unwrap();

    let expected_message = EnableContinuousUpdates {
        enable_flag: true,
        x_position: 0,
        y_position: 0,
        width,
        height,
    };
    assert_encoded_expected_message(expected_message, &mut out);
    assert!(session.ctx().continuous_updates);

    // Server disables continuous updates.
    session_input_message(&mut session, EndOfContinuousUpdates, ready_to_process, &mut out).unwrap();

    assert!(!session.ctx().continuous_updates);
}

#[test]
fn fence_message() {
    let width = 100;
    let height = 100;
    let (mut session, ready_to_process) = rfbext_session_bootstrap(width, height);
    let mut out = WriteBuf::new();

    let payload = VncSlice::default();

    let message = Fence {
        flags: FenceFlags::BLOCK_BEFORE | FenceFlags::BLOCK_AFTER | FenceFlags::SYNC_NEXT | FenceFlags::REQUEST,
        payload: payload.clone(),
    };
    session_input_message(&mut session, message, ready_to_process, &mut out).unwrap();

    let expected_message = Fence {
        flags: FenceFlags::BLOCK_BEFORE | FenceFlags::BLOCK_AFTER,
        payload,
    };
    assert_encoded_expected_message(expected_message, &mut out);
}
