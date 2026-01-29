use anyhow::{Context as _, anyhow, bail};
use http::HeaderValue;
use http::header::{ACCEPT, CONTENT_TYPE};
use ironvnc::core::Secret;
use ironvnc::idrac_pdu::client_messages::{KEY2_LENGTH, Key2};
use rand::distr::Alphanumeric;
use rand::rngs::{ChaCha8Rng, SysRng};
use rand::{RngExt as _, SeedableRng as _};
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use {form_urlencoded, reqwest};

use crate::certificate_verification;

pub struct SessionStart;
pub struct QueryRequest;
pub struct Ticketing;

const HTTPS_SCHEME: &str = "https://";

#[derive(Debug, Serialize, Clone, Eq, PartialEq, Default)]
struct SessionTypeName {
    #[serde(rename = "SessionTypeName")]
    inner: String,
}

impl SessionTypeName {
    const SESSION_TYPE_NAME_LENGTH: usize = 16;

    fn new() -> Self {
        let rand = ChaCha8Rng::try_from_rng(&mut SysRng).expect("failed to construct ChaCha8Rng");
        let inner = rand
            .sample_iter(&Alphanumeric)
            .take(Self::SESSION_TYPE_NAME_LENGTH)
            .map(char::from)
            .collect();

        Self { inner }
    }
}
#[derive(Debug, Deserialize, Clone, Eq, PartialEq, Default)]
struct TemporaryCredentials {
    #[serde(rename = "TempUsername")]
    username: String,
    #[serde(rename = "TempPassword")]
    password: String,
}

#[derive(Debug)]
pub struct IdracHttpsClient<IdracClientState = SessionStart> {
    state: core::marker::PhantomData<IdracClientState>,
    host: String,
    port: u16,
    username: String,
    password: Secret<String>,
    client: Client,
    temporary_credentials: TemporaryCredentials,
    vcsid2: Key2,
    ticket: String,
}

impl IdracHttpsClient<SessionStart> {
    const GET_KVM_SESSION_PATH: &'static str = "/redfish/v1/Managers/iDRAC.Embedded.1/Oem/Dell/DelliDRACCardService/Actions/DelliDRACCardService.GetKVMSession";
    pub async fn get_kvm_session_info(
        host: String,
        port: u16,
        username: String,
        password: Secret<String>,
    ) -> anyhow::Result<IdracHttpsClient<QueryRequest>> {
        let config = certificate_verification::danger::create_insecure_config();

        let client = Client::builder().use_preconfigured_tls(config).build()?;

        let url = Url::parse(format!("{HTTPS_SCHEME}{host}:{port}").as_ref())
            .context("failed to parse Url")?
            .join(Self::GET_KVM_SESSION_PATH)
            .context("failed to join Url")?;

        let body = serde_json::to_string(&SessionTypeName::new()).context("SessionTypeName serialization failed")?;

        let res = client
            .post(url)
            .basic_auth(&username, Some(password.as_ref()))
            .header(ACCEPT, HeaderValue::from_static("application/json"))
            .header(CONTENT_TYPE, HeaderValue::from_static("application/json"))
            .body(body)
            .send()
            .await
            .context("failed to send session info")?
            .error_for_status()
            .context("session info failed")?;

        let temporary_credentials = res
            .json::<TemporaryCredentials>()
            .await
            .context("failed to parse a temporary credentials")?;

        Ok(IdracHttpsClient {
            state: core::marker::PhantomData,
            host,
            port,
            username,
            password,
            client,
            temporary_credentials,
            vcsid2: Key2::default(),
            ticket: String::new(),
        })
    }
}

impl IdracHttpsClient<QueryRequest> {
    const URL_PATH: &'static str = "/console";

    pub async fn get_tunnel_address(
        self,
        force_ws_port: bool,
        force_firmware_v7: bool,
    ) -> anyhow::Result<IdracHttpsClient<Ticketing>> {
        if force_firmware_v7 {
            self.get_tunnel_address_v7(force_ws_port).await
        } else {
            Err(anyhow!(
                "iDRAC connection for firmware versions 6 and earlier is not implemented"
            ))
        }
    }

    async fn get_tunnel_address_v7(self, force_ws_port: bool) -> anyhow::Result<IdracHttpsClient<Ticketing>> {
        let mut url = Url::parse(
            format!(
                "{scheme}{host}:{port}{path}",
                scheme = HTTPS_SCHEME,
                host = self.host,
                port = self.port,
                path = Self::URL_PATH
            )
            .as_ref(),
        )
        .context("failed to parse Url")?;

        url.query_pairs_mut()
            .append_pair("username", &self.username)
            .append_pair("tempUsername", self.temporary_credentials.username.as_ref())
            .append_pair("tempPassword", self.temporary_credentials.password.as_ref());

        let res = self
            .client
            .get(url)
            .send()
            .await
            .context("failed to send a ticket request")?
            .error_for_status()
            .context("failed to get a ticket")?;

        let query = res.url().query().context("failed to get a response query")?;

        let query_params: std::collections::HashMap<String, String> =
            form_urlencoded::parse(query.as_bytes()).into_owned().collect();

        let mut vcsid2 = [0u8; KEY2_LENGTH];

        let vcsid2_query = query_params
            .get("VCSID2")
            .context("unable to get 'vcsid' field in query")?;

        if vcsid2_query.len() < KEY2_LENGTH {
            bail!("VCSID2 is smaller than 24 bytes")
        }

        vcsid2[..KEY2_LENGTH].copy_from_slice(&vcsid2_query.as_bytes()[..KEY2_LENGTH]);

        let ip = query_params.get("ip").context("unable to get 'ip' field in query")?;

        let vcsid = query_params
            .get("VCSID")
            .context("unable to get 'VCSID' field in query")?;

        let port = if force_ws_port {
            self.port.to_string()
        } else {
            query_params
                .get("vmport")
                .context("unable to get 'vmport' field in query")?
                .to_owned()
        };

        let ticket = format!("wss://{ip}:{port}/vnc/vconsole?vck={vcsid}");

        Ok(IdracHttpsClient {
            state: core::marker::PhantomData,
            host: self.host,
            port: self.port,
            username: self.username,
            password: self.password,
            client: self.client,
            temporary_credentials: self.temporary_credentials,
            vcsid2,
            ticket,
        })
    }
}

impl IdracHttpsClient<Ticketing> {
    pub fn vcsid2(&self) -> Key2 {
        self.vcsid2
    }

    pub fn ticket(&self) -> &str {
        self.ticket.as_ref()
    }
}
