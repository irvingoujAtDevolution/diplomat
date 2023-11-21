macro_rules! windows_skip {
    () => {
        if cfg!(target_os = "windows") {
            eprintln!("Skip (unsupported on windows)");
            return Ok(());
        }
    };
}

macro_rules! trace {
    ($($arg:tt)*) => {{
        if $crate::is_verbose() {
            eprintln!($($arg)*);
        }
    }};
}
