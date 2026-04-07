use irontightvnc_pdu::{
    OwnedTightUnixLoginCredentials, SecuritySubtypeList, SelectCapability, TightSecuritySubtype, TightTunnelCapability,
    TunnelList,
};
use ironvnc_core::VncStr;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, *};
use proptest::prop_oneof;

pub fn tight_tunnel_capability() -> impl Strategy<Value = TightTunnelCapability> {
    Just(TightTunnelCapability::NO_TUNNEL)
}

pub fn tight_tunnel_list() -> impl Strategy<Value = TunnelList> {
    vec(tight_tunnel_capability(), 0..10usize).prop_map(|tunnels| TunnelList { tunnels })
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

pub fn tight_security_subtype_list() -> impl Strategy<Value = SecuritySubtypeList> {
    vec(tight_security_subtype(), 0..10usize).prop_map(|security_subtypes| SecuritySubtypeList { security_subtypes })
}

pub fn tight_select_capability() -> impl Strategy<Value = SelectCapability> {
    any::<i32>().prop_map(|code| SelectCapability { code })
}

pub fn tight_unix_login_credentials() -> impl Strategy<Value = OwnedTightUnixLoginCredentials> {
    (vec(any::<u8>(), 0..20usize), vec(any::<u8>(), 0..20usize)).prop_map(|(username, password)| {
        OwnedTightUnixLoginCredentials {
            username: VncStr::from_bytes(username),
            password: VncStr::from_bytes(password),
        }
    })
}
