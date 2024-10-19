use anyhow::{anyhow, Context};
use base64::prelude::BASE64_STANDARD;
use base64::Engine;
use ironvnc::core::Secret;
use reqwest;
use reqwest::{Client, StatusCode, Url};
use serde::de::Visitor;
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

use crate::certificate_verification;

pub struct SessionStart;
pub struct VersionRequest;
pub struct Ticketing;

const HTTPS_SCHEME: &str = "https://";

#[derive(Debug)]
pub struct VmrcHttpsClient<VmrcClientState = SessionStart> {
    state: core::marker::PhantomData<VmrcClientState>,
    host: String,
    username: String,
    password: Secret<String>,
    vmid: String,
    client: Client,
    session_id: String,
    version: VCenterVersion,
}

impl VmrcHttpsClient<SessionStart> {
    pub async fn start_session(
        host: String,
        username: String,
        password: Secret<String>,
        vmid: String,
    ) -> anyhow::Result<VmrcHttpsClient<VersionRequest>> {
        let config = certificate_verification::danger::create_insecure_config();

        let client = Client::builder().use_preconfigured_tls(config).build()?;

        let url = Url::parse(format!("{HTTPS_SCHEME}{host}").as_ref())
            .context("failed to parse Url")?
            .join("rest/com/vmware/cis/session")
            .context("failed to join Url")?;

        let header_value = format!(
            "Basic {}",
            BASE64_STANDARD.encode(format!("{}:{}", username, password.as_ref()))
        );

        let res = client
            .post(url)
            .header(reqwest::header::AUTHORIZATION, header_value)
            .send()
            .await
            .context("failed to build session id request")?;

        let status = res.status();

        if status != StatusCode::OK {
            return Err(anyhow!("start session request returned with status ({})", status,));
        }

        let session_id = res
            .json::<SessionIdResponse>()
            .await
            .context("failed to get body out of session id response")?;

        trace!(session_id = ?session_id.value, "Acquired session id");

        let new_entity = VmrcHttpsClient {
            state: core::marker::PhantomData,
            host,
            username,
            password,
            vmid,
            client,
            session_id: session_id.value,
            version: VCenterVersion::default(),
        };

        Ok(new_entity)
    }
}

impl VmrcHttpsClient<VersionRequest> {
    pub async fn check_version(self) -> anyhow::Result<VmrcHttpsClient<Ticketing>> {
        let url = Url::parse(format!("{HTTPS_SCHEME}{}", &self.host).as_ref())
            .context("failed to parse Url")?
            .join("rest/appliance/system/version")
            .context("failed to join Url")?;

        let res = self
            .client
            .get(url)
            .header("vmware-api-session-id", &self.session_id)
            .send()
            .await
            .context("failed to build version request")?;

        let status = res.status();

        if status != StatusCode::OK {
            return Err(anyhow!("check version request returned with status ({})", status,));
        }

        let version = res
            .json::<VCenterVersionResponse>()
            .await
            .context("failed to get body out of version response")?;

        trace!(?version, "Acquired vCenter version info");

        let new_entity = VmrcHttpsClient {
            state: core::marker::PhantomData,
            host: self.host,
            username: self.username,
            password: self.password,
            vmid: self.vmid,
            client: self.client,
            session_id: self.session_id,
            version: version.value.version,
        };

        Ok(new_entity)
    }
}

impl VmrcHttpsClient<Ticketing> {
    pub async fn acquire_web_mks_ticket(&self) -> anyhow::Result<String> {
        let spec = CreateTicketAPIRequest {
            ty: "WEBMKS".to_owned(),
        };

        let body = if self.version.major >= 7 && self.version.revision >= 3 {
            serde_json::to_string(&spec)
        } else {
            serde_json::to_string(&CreateTicketRESTRequest { spec })
        }
        .map_err(|error| anyhow!("unable to serialize ticket request: {error}"))?;

        let url = Url::parse(format!("{HTTPS_SCHEME}{}", &self.host).as_ref())
            .context("failed to parse Url")?
            .join(format!("/api/vcenter/vm/{}/console/tickets", self.vmid.as_str()).as_str())
            .context("failed to join Url")?;

        let res = self
            .client
            .post(url)
            .header("vmware-api-session-id", &self.session_id)
            .header(reqwest::header::CONTENT_TYPE, "application/json; charset=utf-8")
            .body(body)
            .send()
            .await
            .context("failed to build ticket request")?;

        let status = res.status();

        if status != StatusCode::CREATED {
            return Err(anyhow!("ticket request returned with status ({})", status));
        }

        let ticket = res
            .json::<VmrcTicketResponse>()
            .await
            .context("unable to deserialize ticket response")?;

        Ok(ticket.ticket)
    }
}

#[derive(Serialize, Deserialize, Debug)]
struct SessionIdResponse {
    value: String,
}

#[derive(Serialize, Deserialize, Debug)]
struct VCenterVersionResponse {
    value: VCenterVersionInfo,
}

#[derive(Serialize, Deserialize, Debug)]
struct VCenterVersionInfo {
    summary: String,
    install_time: String,
    product: String,
    build: String,
    #[serde(rename = "releasedate")]
    release_date: String,
    #[serde(rename = "type")]
    ty: String,
    version: VCenterVersion,
}

#[derive(Debug, Default)]
struct VCenterVersion {
    major: u8,
    minor: u8,
    build: u8,
    revision: u32,
}

impl<'de> Deserialize<'de> for VCenterVersion {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct VersionVisitor;

        impl<'de> Visitor<'de> for VersionVisitor {
            type Value = VCenterVersion;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a version string like '8.0.2.00300'")
            }

            fn visit_str<E>(self, value: &str) -> Result<VCenterVersion, E>
            where
                E: de::Error,
            {
                let mut parts = value.split('.');

                let major = parts
                    .next()
                    .ok_or(de::Error::missing_field("major"))?
                    .parse::<u8>()
                    .map_err(de::Error::custom)?;

                let minor = parts
                    .next()
                    .ok_or(de::Error::missing_field("minor"))?
                    .parse::<u8>()
                    .map_err(de::Error::custom)?;

                let build = parts
                    .next()
                    .ok_or(de::Error::missing_field("build"))?
                    .parse::<u8>()
                    .map_err(de::Error::custom)?;

                let revision = parts
                    .next()
                    .ok_or(de::Error::missing_field("revision"))?
                    .parse::<u32>()
                    .map_err(de::Error::custom)?;

                Ok(VCenterVersion {
                    major,
                    minor,
                    build,
                    revision,
                })
            }
        }

        deserializer.deserialize_str(VersionVisitor)
    }
}

impl Serialize for VCenterVersion {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let version_string = format!("{}.{}.{}.{:05}", self.major, self.minor, self.build, self.revision);

        serializer.serialize_str(&version_string)
    }
}

#[derive(Serialize, Deserialize, Debug)]
struct CreateTicketAPIRequest {
    #[serde(rename = "type")]
    ty: String,
}

#[derive(Serialize, Deserialize, Debug)]
struct CreateTicketRESTRequest {
    spec: CreateTicketAPIRequest,
}

#[derive(Serialize, Deserialize, Debug)]
struct VmrcTicketResponse {
    ticket: String,
}
