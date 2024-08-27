use ironvnc_core::{GetHint, Hint};
use ironvnc_vmware_pdu::client_messages::{ClientCaps, VmrcClientMessage};
use ironvnc_vmware_pdu::server_messages::{ServerCaps, VmrcServerMessage};
use proptest::prelude::prop;
use proptest::prop_oneof;
use proptest::strategy::Strategy;

use crate::rfb::payload;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(client_message()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(server_message()).prop_map(|(message, payload)| (message.hint(), payload)),
    ]
    .no_shrink()
}

pub fn client_message() -> impl Strategy<Value = VmrcClientMessage> {
    prop_oneof![client_caps().prop_map(VmrcClientMessage::Caps)]
}

fn client_caps() -> impl Strategy<Value = ClientCaps> {
    prop::num::u32::ANY.prop_map(ClientCaps::from_bits_retain)
}

pub fn server_message() -> impl Strategy<Value = VmrcServerMessage> {
    prop_oneof![server_caps().prop_map(VmrcServerMessage::Caps),]
}

fn server_caps() -> impl Strategy<Value = ServerCaps> {
    prop::num::u32::ANY.prop_map(ServerCaps::from_bits_retain)
}
