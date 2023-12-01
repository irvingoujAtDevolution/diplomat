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
