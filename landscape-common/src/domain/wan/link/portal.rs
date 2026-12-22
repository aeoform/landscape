//! Declarative HTTP exchange for one WAN. Request destinations are literal.
//! Only values in headers, query parameters and bodies are templated.
use std::collections::{BTreeMap, HashSet};
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::WanLinkConfigError;
use crate::database::{
    ServiceConfigError, repository::LandscapeDBStore, validator::ValidatableConfig,
};
use crate::utils::{id::gen_database_uuid, time::get_f64_timestamp};
use landscape_macro::{LdCreate, LdUpdate};
use uuid::Uuid;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct WanLinkPortalConfig {
    pub enable: bool,
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<String>))]
    pub dns_servers: Vec<Ipv4Addr>,
    pub interval_secs: Option<u16>,
    pub retry_interval_secs: Option<u16>,
    pub credentials: PortalCredentials,
    pub profile_id: Option<Uuid>,
}

/// Reusable HTTP exchange. Credentials and scheduling belong to the link.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, LdCreate, LdUpdate)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct PortalProfile {
    #[serde(default = "gen_database_uuid")]
    #[cfg_attr(feature = "openapi", schema(required = false))]
    pub id: Uuid,
    pub name: String,
    pub remark: Option<String>,
    #[serde(default = "get_f64_timestamp")]
    #[cfg_attr(feature = "openapi", schema(required = false))]
    pub update_at: f64,
    pub probe: PortalProbe,
    pub login: Vec<PortalHttpStep>,
    pub keepalive: Option<PortalKeepalive>,
    pub logout: Option<PortalHttpStep>,
}

impl LandscapeDBStore<Uuid> for PortalProfile {
    fn get_id(&self) -> Uuid {
        self.id
    }
    fn get_update_at(&self) -> f64 {
        self.update_at
    }
    fn set_update_at(&mut self, ts: f64) {
        self.update_at = ts;
    }
}

impl ValidatableConfig for PortalProfile {
    fn validate(&self) -> Result<(), ServiceConfigError> {
        self.validate_steps(true).map_err(Into::into)
    }
}

// Request templates can also contain confidential values.
impl std::fmt::Debug for PortalHttpRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PortalHttpRequest").finish_non_exhaustive()
    }
}
impl std::fmt::Debug for WanLinkPortalConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WanLinkPortalConfig").field("enable", &self.enable).finish_non_exhaustive()
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(default, deny_unknown_fields)]
pub struct PortalCredentials {
    pub username: String,
    /// Omitted from WAN REST responses. On update, omission preserves the stored value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct PortalProbe {
    pub request: PortalHttpRequest,
    pub online: PortalResponseMatch,
    pub login_required: PortalResponseMatch,
    /// Only evaluated on a login_required response.
    #[serde(default)]
    pub extract: BTreeMap<String, PortalExtract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct PortalKeepalive {
    pub interval_secs: u16,
    pub step: PortalHttpStep,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct PortalHttpStep {
    pub name: String,
    pub request: PortalHttpRequest,
    #[serde(default)]
    pub extract: BTreeMap<String, PortalExtract>,
    /// Defaults to any 2xx response.
    pub expect: Option<PortalResponseMatch>,
    /// A definitive login rejection pauses authentication until the section restarts.
    pub rejected: Option<PortalResponseMatch>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct PortalHttpRequest {
    pub method: PortalHttpMethod,
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub query: BTreeMap<String, String>,
    #[serde(default)]
    pub body: PortalRequestBody,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "UPPERCASE")]
pub enum PortalHttpMethod {
    Get,
    Post,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "t", rename_all = "snake_case", deny_unknown_fields)]
pub enum PortalRequestBody {
    #[default]
    None,
    Form {
        fields: BTreeMap<String, String>,
    },
    Json {
        value: Value,
    },
    Raw {
        content_type: String,
        content: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "t", rename_all = "snake_case", deny_unknown_fields)]
pub enum PortalExtract {
    LocationQuery { key: String },
    Header { name: String },
    Json { path: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "t", rename_all = "snake_case", deny_unknown_fields)]
pub enum PortalResponseMatch {
    Status { code: u16 },
    BodyContains { text: String },
    JsonEq { path: String, value: Value },
}

fn invalid(reason: &'static str) -> WanLinkConfigError {
    WanLinkConfigError::InvalidPortal { reason }
}

fn identifier(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl PortalResponseMatch {
    fn valid(&self) -> bool {
        match self {
            Self::Status { code } => (100..=599).contains(code),
            Self::BodyContains { text } => !text.is_empty(),
            Self::JsonEq { path, .. } => path.is_empty() || path.starts_with('/'),
        }
    }
}

fn check_template(mut input: &str, known: &HashSet<String>) -> Result<(), WanLinkConfigError> {
    while let Some((_, rest)) = input.split_once("${") {
        let (key, tail) =
            rest.split_once('}').ok_or_else(|| invalid("unclosed template variable"))?;
        if !known.contains(key) {
            return Err(invalid("unknown or unavailable template variable"));
        }
        input = tail;
    }
    Ok(())
}

fn check_json(value: &Value, known: &HashSet<String>) -> Result<(), WanLinkConfigError> {
    match value {
        Value::String(s) => check_template(s, known),
        Value::Array(a) => a.iter().try_for_each(|v| check_json(v, known)),
        Value::Object(m) => m.values().try_for_each(|v| check_json(v, known)),
        _ => Ok(()),
    }
}

impl PortalHttpRequest {
    fn validate(&self, known: &HashSet<String>) -> Result<(), WanLinkConfigError> {
        let uri = self.url.parse::<http::Uri>().map_err(|_| invalid("invalid URL"))?;
        if !matches!(uri.scheme_str(), Some("http" | "https"))
            || uri.host().is_none_or(str::is_empty)
            || uri.authority().is_none_or(|a| {
                a.as_str().contains('@') || (a.as_str() != a.host() && a.port().is_none())
            })
            || self.url.contains(['{', '}', '#', '\\'])
        {
            return Err(invalid("expected a fixed HTTP(S) URL without userinfo or fragment"));
        }
        if self.method == PortalHttpMethod::Get && self.body != PortalRequestBody::None {
            return Err(invalid("GET must not have a body"));
        }
        for value in self.query.values().chain(self.headers.values()) {
            check_template(value, known)?;
        }
        match &self.body {
            PortalRequestBody::None => {}
            PortalRequestBody::Form { fields } => {
                for value in fields.values() {
                    check_template(value, known)?;
                }
            }
            PortalRequestBody::Json { value } => check_json(value, known)?,
            PortalRequestBody::Raw { content_type, content } => {
                if http::HeaderValue::from_str(content_type).is_err() {
                    return Err(invalid("invalid content type"));
                }
                check_template(content, known)?;
            }
        }
        for (name, value) in &self.headers {
            let name =
                name.parse::<http::HeaderName>().map_err(|_| invalid("invalid header name"))?;
            if matches!(
                name.as_str(),
                "host"
                    | "content-length"
                    | "transfer-encoding"
                    | "connection"
                    | "cookie"
                    | "upgrade"
            ) || http::HeaderValue::from_str(value).is_err()
            {
                return Err(invalid("invalid or reserved request header"));
            }
        }
        Ok(())
    }
}

fn validate_extract(fields: &BTreeMap<String, PortalExtract>) -> Result<(), WanLinkConfigError> {
    for (key, source) in fields {
        let valid = match source {
            PortalExtract::LocationQuery { key } => !key.is_empty(),
            PortalExtract::Header { name } => {
                !name.eq_ignore_ascii_case("set-cookie") && name.parse::<http::HeaderName>().is_ok()
            }
            PortalExtract::Json { path } => path.is_empty() || path.starts_with('/'),
        };
        if !identifier(key) || !valid {
            return Err(invalid("invalid variable or extraction rule"));
        }
    }
    Ok(())
}

impl WanLinkPortalConfig {
    pub fn validate(&self) -> Result<(), WanLinkConfigError> {
        if !self.enable {
            return Ok(());
        }
        if self.profile_id.is_none() {
            return Err(invalid("profile required"));
        }
        if self.interval_secs == Some(0) || self.retry_interval_secs == Some(0) {
            return Err(invalid("intervals must be positive"));
        }
        if self
            .dns_servers
            .iter()
            .any(|ip| ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast())
        {
            return Err(invalid("invalid DNS server address"));
        }
        Ok(())
    }
}

impl PortalProfile {
    pub fn validate_binding(&self, link: &WanLinkPortalConfig) -> Result<(), WanLinkConfigError> {
        if link.profile_id != Some(self.id) {
            return Err(invalid("profile ID mismatch"));
        }
        self.validate_steps(!link.enable || link.credentials.password.is_some())
    }

    fn validate_steps(&self, password_available: bool) -> Result<(), WanLinkConfigError> {
        if self.name.trim().is_empty() {
            return Err(invalid("profile name required"));
        }
        if self.keepalive.as_ref().is_some_and(|k| k.interval_secs == 0) {
            return Err(invalid("keepalive interval must be positive"));
        }
        let probe = &self.probe;
        let mut known: HashSet<String> =
            ["wan.ipv4", "wan.mac", "timestamp"].into_iter().map(str::to_owned).collect();
        probe.request.validate(&known)?;
        if probe.request.method != PortalHttpMethod::Get
            || !probe.online.valid()
            || !probe.login_required.valid()
            || probe.online == probe.login_required
        {
            return Err(invalid("expected a GET probe with distinct online and login rules"));
        }
        validate_extract(&probe.extract)?;
        known.extend(probe.extract.keys().map(|k| format!("probe.{k}")));
        known.insert("username".into());
        if password_available {
            known.insert("password".into());
        }
        if self.login.is_empty() || self.login.len() > 16 {
            return Err(invalid("expected 1 to 16 login steps"));
        }
        let mut names = HashSet::from(["probe", "wan"]);
        for (index, step) in self
            .login
            .iter()
            .chain(self.keepalive.iter().map(|k| &k.step))
            .chain(self.logout.iter())
            .enumerate()
        {
            if !identifier(&step.name) || !names.insert(&step.name) {
                return Err(invalid("step names must be unique alphanumeric identifiers"));
            }
            step.request.validate(&known)?;
            if index < self.login.len() {
                known.extend(step.extract.keys().map(|k| format!("{}.{k}", step.name)));
            }
            validate_extract(&step.extract)?;
            if step.expect.iter().chain(&step.rejected).any(|rule| !rule.valid()) {
                return Err(invalid("invalid response match"));
            }
        }
        Ok(())
    }
}
