use ironard_impl::ArdEncryptionContext;
use ironard_pdu::{ArdStateChange, ArdStateChangeEvent, OwnedArdEncryptedMessage};
use ironvnc_core::{Encode as _, VncSlice};
use ironvnc_rfc6143_pdu::client::FramebufferUpdateRequest;

#[test]
fn handle_ard_decrypt_server_messages() {
    let key = [
        224, 166, 248, 88, 205, 103, 193, 47, 255, 194, 121, 87, 195, 246, 162, 64,
    ];
    let iv = [
        107, 194, 93, 187, 63, 171, 192, 58, 38, 180, 143, 129, 231, 220, 98, 255,
    ];

    let mut ard_encryption_context = ArdEncryptionContext::new(key.into(), iv.into());

    let message = ArdStateChange {
        flags: 0,
        event_type: ArdStateChangeEvent::CURSOR_IS_VISIBLE,
        data: VncSlice::default(),
    }
    .encode_vec()
    .unwrap();

    let encrypted_message1 = OwnedArdEncryptedMessage {
        encrypted_message: VncSlice::from_slice(&[
            21, 189, 178, 157, 73, 217, 92, 63, 169, 253, 188, 201, 88, 128, 240, 122, 80, 65, 245, 31, 154, 215, 74,
            132, 218, 220, 9, 34, 81, 58, 137, 103,
        ]),
    };

    let encrypted_message2 = OwnedArdEncryptedMessage {
        encrypted_message: VncSlice::from_slice(&[
            120, 125, 46, 190, 156, 182, 23, 235, 102, 160, 29, 219, 14, 206, 52, 146, 155, 62, 88, 249, 74, 85, 166,
            178, 124, 80, 84, 89, 237, 50, 48, 5,
        ]),
    };

    let payload = ard_encryption_context.decrypt(encrypted_message1).unwrap();
    assert_eq!(message, payload);

    let payload = ard_encryption_context.decrypt(encrypted_message2).unwrap();
    assert_eq!(message, payload);
}

#[test]
fn handle_ard_encrypt_client_messages() {
    let key = [
        224, 166, 248, 88, 205, 103, 193, 47, 255, 194, 121, 87, 195, 246, 162, 64,
    ];
    let iv = [
        107, 194, 93, 187, 63, 171, 192, 58, 38, 180, 143, 129, 231, 220, 98, 255,
    ];

    let message = FramebufferUpdateRequest {
        incremental: true,
        x_position: 0,
        y_position: 0,
        width: 1920,
        height: 1080,
    }
    .encode_vec()
    .unwrap();

    let expected_encrypted_payload1 = [
        136, 171, 153, 120, 57, 7, 160, 35, 54, 13, 59, 165, 224, 242, 175, 221, 141, 44, 32, 31, 49, 85, 96, 210, 197,
        68, 51, 233, 221, 130, 171, 148,
    ];
    let expected_encrypted_payload2 = [
        92, 242, 19, 94, 173, 182, 45, 191, 219, 253, 40, 96, 58, 223, 63, 84, 40, 26, 50, 87, 239, 230, 240, 191, 10,
        153, 47, 43, 212, 199, 161, 192,
    ];

    let mut ard_encryption_context = ArdEncryptionContext::new(key.into(), iv.into());

    let encrypted_message = ard_encryption_context.encrypt(&message).unwrap();
    assert_eq!(
        encrypted_message.encrypted_message.as_ref(),
        &expected_encrypted_payload1
    );

    let encrypted_message = ard_encryption_context.encrypt(&message).unwrap();
    assert_eq!(
        encrypted_message.encrypted_message.as_ref(),
        &expected_encrypted_payload2
    );
}
