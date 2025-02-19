use irontightvnc_pdu::{
    OwnedTightUnixLoginCredentials, SecuritySubtypeList, SelectCapability, TightSecuritySubtype, TightTunnelCapability,
    TunnelList,
};
use ironvnc_core::VncStr;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, *};
use proptest::{prop_compose, prop_oneof};

pub fn tight_tunnel_capability() -> impl Strategy<Value = TightTunnelCapability> {
    Just(TightTunnelCapability::NO_TUNNEL)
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
        Just(TightSecuritySubtype::NONE),
        Just(TightSecuritySubtype::VNC_AUTHENTICATION),
        Just(TightSecuritySubtype::VENCRYPT),
        Just(TightSecuritySubtype::SASL),
        Just(TightSecuritySubtype::UNIX_LOGIN_AUTHENTICATION),
        Just(TightSecuritySubtype::EXTERNAL_AUTHENTICATION),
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
