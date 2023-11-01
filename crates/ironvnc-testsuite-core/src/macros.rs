#[macro_export]
macro_rules! encode_decode_round_trip_tests {
    (generator_module: $generator_module:ident, $( $generator_name:ident ; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in $generator_module::$generator_name())| {
                    $crate::assert_encode_decode_round_trip_property(message);
                })
            }
        )+
    };
}

#[macro_export]
macro_rules! frame_length_tests {
    (generator_module: $generator_module:ident, $( $generator_name:ident; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in $generator_module::$generator_name())| {
                     $crate::assert_amount_wrote_equal_frame_length_property(message);
                })
            }
        )+
    };
}
