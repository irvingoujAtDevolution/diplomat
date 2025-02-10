use irontightvnc_pdu::{
    OwnedTightUnixLoginCredentials, SecuritySubtypeList, SelectCapability, TightSecuritySubtype, TightTunnelCapability,
    TightUnixLoginCredentials, TunnelList,
};
use ironvnc_core::{Hint, StaticHint, VncStr};
use proptest::collection::vec;
use proptest::prelude::*;

use crate::rfb::payload;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(tight_tunnel_capability()).prop_map(|(_, payload)| (TightTunnelCapability::HINT, payload)),
        payload(tight_tunnel_list()).prop_map(|(_, payload)| (TunnelList::HINT, payload)),
        payload(tight_security_subtype()).prop_map(|(_, payload)| (TightSecuritySubtype::HINT, payload)),
        payload(tight_security_subtype_list()).prop_map(|(_, payload)| (SecuritySubtypeList::HINT, payload)),
        payload(tight_select_capability()).prop_map(|(_, payload)| (SelectCapability::HINT, payload)),
        payload(tight_unix_login_credentials()).prop_map(|(_, payload)| (TightUnixLoginCredentials::HINT, payload)),
    ]
    .no_shrink()
}

pub fn tight_tunnel_capability() -> impl Strategy<Value = TightTunnelCapability> {
    Just(TightTunnelCapability::NoTunnel)
}

prop_compose! {
    pub fn tight_tunnel_list()
        (
            tunnels in vec(tight_tunnel_capability(), 0..10usize)
        ) -> TunnelList {
        TunnelList {
            tunnels,
        }
    }
}

pub fn tight_security_subtype() -> impl Strategy<Value = TightSecuritySubtype> {
    prop_oneof![
        Just(TightSecuritySubtype::None),
        Just(TightSecuritySubtype::VncAuth),
        Just(TightSecuritySubtype::VeNCrypt),
        Just(TightSecuritySubtype::SASL),
        Just(TightSecuritySubtype::UnixLoginAuth),
        Just(TightSecuritySubtype::ExternalAuth),
    ]
}

prop_compose! {
    pub fn tight_security_subtype_list()
        (
            security_subtypes in vec(tight_security_subtype(), 0..10usize)
        ) -> SecuritySubtypeList {
        SecuritySubtypeList {
            security_subtypes,
        }
    }
}

prop_compose! {
    pub fn tight_select_capability()
        (
            code in any::<i32>()
        ) -> SelectCapability {
        SelectCapability {
            code,
        }
    }
}

prop_compose! {
    pub fn tight_unix_login_credentials()
        (
            username in vec(any::<u8>(), 0..20usize),
            password in vec(any::<u8>(), 0..20usize),
        ) -> OwnedTightUnixLoginCredentials {
        OwnedTightUnixLoginCredentials {
            username: VncStr::from_bytes(username),
            password: VncStr::from_bytes(password),
        }
    }
}
