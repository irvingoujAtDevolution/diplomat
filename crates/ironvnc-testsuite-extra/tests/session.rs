use ironvnc_core::PixelFormat;
use ironvnc_idrac_impl::transfer_session_state;
use ironvnc_rfc6143_pdu::initialisation::Rfc6143OwnedServerInit;
use ironvnc_session::{PixelLayout, SessionBuilder, SessionEvent};

#[test]
fn transfer_session_state_successfully() {
    #[derive(Debug, PartialEq)]
    struct ExtFrom;
    #[derive(Debug, PartialEq)]
    struct ExtTo;

    let (mut session_from, _) = SessionBuilder::new(
        Box::new(Rfc6143OwnedServerInit {
            framebuffer_width: 1,
            framebuffer_height: 1,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
        }),
        PixelLayout::Rgba,
    )
    .build()
    .expect("SessionBuilder::build shouldn't fail with valid parameters");

    let (mut session_to, _) = SessionBuilder::new(
        Box::new(Rfc6143OwnedServerInit {
            framebuffer_width: 1,
            framebuffer_height: 1,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
        }),
        PixelLayout::Rgba,
    )
    .build()
    .expect("SessionBuilder::build shouldn't fail with valid parameters");

    session_to.ctx_mut().extensions.insert(ExtTo);

    session_from.ctx_mut().extensions.insert(ExtFrom);
    session_from.ctx_mut().event_queue.enqueue(SessionEvent::PointerHidden);

    transfer_session_state(&mut session_from, &mut session_to);

    let mut events_iter = core::mem::take(&mut session_to.ctx_mut().event_queue).into_iter();
    // Check whether extensions and events were not override.
    assert!(session_to.ctx().extensions.get::<ExtTo>().is_some());
    // After building, session has two `Callback` events.
    assert!(matches!(events_iter.next().unwrap(), SessionEvent::Callback(_)));
    assert!(matches!(events_iter.next().unwrap(), SessionEvent::Callback(_)));

    // Check whether state was transferred.
    assert!(session_to.ctx().extensions.get::<ExtFrom>().is_some());

    assert!(matches!(events_iter.next().unwrap(), SessionEvent::Callback(_)));
    assert!(matches!(events_iter.next().unwrap(), SessionEvent::Callback(_)));
    assert_eq!(events_iter.next().unwrap(), SessionEvent::PointerHidden);
}
