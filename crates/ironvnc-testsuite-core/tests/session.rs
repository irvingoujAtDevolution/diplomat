use ironvnc_core::PixelFormat;
use ironvnc_session::Extensions;

#[test]
fn extensions() {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct MyExt {
        flag: bool,
    }

    let mut extensions = Extensions::new();

    let original = MyExt { flag: true };
    extensions.insert(original);

    let by_ref = extensions.get::<MyExt>().unwrap();
    assert_eq!(original, *by_ref);

    let by_mut = extensions.get_mut::<MyExt>().unwrap();
    by_mut.flag = false;
    assert_ne!(original, *by_mut);

    let unboxed = extensions.remove::<MyExt>().unwrap();
    assert!(!unboxed.flag);
    assert_ne!(original, unboxed);
}

#[test]
fn decorate_action_handler() {
    use ironvnc_core::WriteBuf;
    use ironvnc_rfc6143_pdu::initialisation::Rfc6143ServerInit;
    use ironvnc_session::{PixelLayout, Session, SessionAction, SessionCtx, make_action_handler};

    struct OracleExt {
        flags: u8,
    }

    #[derive(Clone, Copy)]
    struct MyAction;

    impl SessionAction for MyAction {}

    let (mut session, must_poll) = Session::builder(
        Box::new(Rfc6143ServerInit {
            framebuffer_width: 1,
            framebuffer_height: 1,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
        }),
        PixelLayout::Rgba,
    )
    .with_action_handler(make_action_handler(|_: MyAction, ctx: &mut SessionCtx| {
        let previous_value = ctx.extensions.insert(OracleExt { flags: 0 });

        if let Some(oracle) = previous_value {
            assert_eq!(oracle.flags, 1);
            ctx.pointer.x = 2;
        } else {
            assert_eq!(ctx.pointer.x, 0);
            ctx.pointer.x = 1;
        }

        Ok(())
    }))
    .build()
    .expect("SessionBuilder::build shouldn't fail with valid parameters");

    let ready_to_process = session.poll_end(must_poll);

    let mut out = WriteBuf::new();

    let must_poll = session.process_action(MyAction, &mut out, ready_to_process).unwrap();
    let ready_to_process = session.poll_end(must_poll);

    assert!(session.ctx().extensions.get::<OracleExt>().is_some());

    // Decorate an existing action handler by wrapping it into another action handler.
    let mut previous_handler = session.unregister_action_handler::<MyAction>().unwrap();
    session.register_action_handler(make_action_handler(
        move |mut action: MyAction, ctx: &mut SessionCtx, out: &mut WriteBuf| {
            assert_eq!(ctx.pointer.x, 1);

            let oracle = ctx.extensions.get_mut::<OracleExt>().unwrap();
            assert_eq!(oracle.flags, 0);
            oracle.flags = 1;

            // Delegate to the inner handler.
            previous_handler.handle(ctx, &mut action, out).unwrap();
            assert_eq!(ctx.pointer.x, 2);

            let oracle = ctx.extensions.remove::<OracleExt>().unwrap();
            assert_eq!(oracle.flags, 0);

            Ok(())
        },
    ));

    session.process_action(MyAction, &mut out, ready_to_process).unwrap();
    assert!(session.ctx().extensions.get::<OracleExt>().is_none());
}
