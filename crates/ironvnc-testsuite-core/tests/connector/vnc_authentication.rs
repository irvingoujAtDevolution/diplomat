use ironvnc_connector::security_handshake::{VncAuthenticationAuthIdentity, VncAuthenticationHandshake};
use ironvnc_connector::Sequence;

macro_rules! vnc_authentication_step {
    ($($name:ident, pass: $passwd:expr, challenge: $challenge:expr, response: $expected_response:expr;)+) => {
        $(
            #[test]
            fn $name() {
                let auth_identity = VncAuthenticationAuthIdentity::new($passwd);
                let mut handshake = VncAuthenticationHandshake::new(auth_identity);

                let mut out = ::ironvnc_pdu::write_buf::WriteBuf::new();
                handshake.step(&$challenge, &mut out).unwrap();
                let response = out.filled();

                assert_eq!(response, $expected_response);
            }
        )+
    };
}

vnc_authentication_step!(
    short_password,
    pass: b"passwd".to_vec(),
    challenge: [23, 48, 64, 248, 31, 51, 160, 212, 186, 29, 44, 139, 240, 242, 158, 21],
    response: [160, 206, 184, 156, 134, 16, 208, 127, 226, 173, 175, 19, 32, 130, 158, 1];

    eight_char_len_password,
    pass: b"password".to_vec(),
    challenge: [96, 195, 117, 117, 123, 180, 203, 216, 185, 8, 142, 55, 218, 149, 250, 14],
    response: [100, 247, 202, 78, 26, 76, 180, 123, 102, 2, 215, 99, 52, 116, 242, 29];

    long_password,
    pass: b"passqqqQQQ111!!!".to_vec(),
    challenge: [246, 45, 59, 1, 47, 108, 192, 77, 84, 101, 63, 191, 108, 63, 248, 46],
    response: [184, 206, 228, 44, 134, 244, 143, 237, 72, 150, 199, 0, 227, 106, 234, 175];
);
