macro_rules! check {
    ($oracle_module:ident) => {{
        use ironvnc_fuzzing::{generators, oracles};

        const REGRESSION_DATA_FOLDER: &str = concat!(
            env!("CARGO_MANIFEST_DIR"),
            concat!("/test_data/fuzz_regression/", stringify!($oracle_module))
        );

        println!("Read directory {REGRESSION_DATA_FOLDER}");
        for entry in std::fs::read_dir(REGRESSION_DATA_FOLDER).unwrap() {
            let entry = entry.unwrap();
            println!("Check {}", entry.path().display());
            let test_case = std::fs::read(entry.path()).unwrap();
            let test_case = generators::from_data(&test_case).unwrap();
            oracles::$oracle_module::oracle(test_case);
        }
    }};
}

#[test]
pub(crate) fn check_client_connector() {
    check!(client_connector);
}

#[test]
pub(crate) fn check_round_trip() {
    check!(round_trip);
}

#[test]
pub(crate) fn check_encodings_old() {
    check!(encodings_old);
}

#[test]
pub(crate) fn check_message_decoding() {
    check!(message_decoding);
}
