//! Template substitution is single pass. A value supplied by the remote
//! server can never become a template, a request target or a header name.
use std::collections::BTreeMap;
use std::time::SystemTime;

use bytes::Bytes;
use http::{Request, Response, header};
use landscape_common::domain::wan::link::{
    PortalExtract, PortalHttpMethod, PortalHttpRequest, PortalHttpStep, PortalRequestBody,
    PortalResponseMatch,
};
use serde_json::Value;
use url::form_urlencoded;

use super::super::http_client::WanHttpClient;

// No response, URI or submitted data is included in errors or runtime status.
#[derive(Debug, PartialEq)]
pub(super) enum Failure {
    Retry,
    Rejected,
    InvalidConfig,
}

#[derive(Default)]
pub(super) struct Variables(BTreeMap<String, String>);

impl Variables {
    pub fn set(&mut self, name: &str, value: String) {
        self.0.insert(name.to_owned(), value);
    }

    fn render(&self, mut input: &str) -> Result<String, Failure> {
        let mut result = String::new();
        while let Some((prefix, rest)) = input.split_once("${") {
            result.push_str(prefix);
            let (key, tail) = rest.split_once('}').ok_or(Failure::InvalidConfig)?;
            if key == "timestamp" {
                let secs = SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                result.push_str(&secs.to_string());
            } else {
                result.push_str(self.0.get(key).ok_or(Failure::InvalidConfig)?);
            }
            input = tail;
        }
        result.push_str(input);
        Ok(result)
    }

    fn render_json(&self, value: &mut Value) -> Result<(), Failure> {
        match value {
            Value::String(s) => *s = self.render(s)?,
            Value::Array(items) => {
                for item in items {
                    self.render_json(item)?;
                }
            }
            Value::Object(map) => {
                for item in map.values_mut() {
                    self.render_json(item)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn encode(&self, fields: &BTreeMap<String, String>) -> Result<String, Failure> {
        let mut encoded = form_urlencoded::Serializer::new(String::new());
        for (name, value) in fields {
            encoded.append_pair(name, &self.render(value)?);
        }
        Ok(encoded.finish())
    }

    pub fn build(&self, request: &PortalHttpRequest) -> Result<Request<Bytes>, Failure> {
        let mut url = request.url.clone();
        if !request.query.is_empty() {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&self.encode(&request.query)?);
        }
        let mut builder = match request.method {
            PortalHttpMethod::Get => Request::get(url),
            PortalHttpMethod::Post => Request::post(url),
        };
        for (name, template) in &request.headers {
            let mut value = http::HeaderValue::from_str(&self.render(template)?)
                .map_err(|_| Failure::InvalidConfig)?;
            value.set_sensitive(true);
            builder = builder.header(name, value);
        }
        let (content_type, bytes) = match &request.body {
            PortalRequestBody::None => (None, Bytes::new()),
            PortalRequestBody::Form { fields } => {
                (Some("application/x-www-form-urlencoded"), Bytes::from(self.encode(fields)?))
            }
            PortalRequestBody::Json { value } => {
                let mut value = value.clone();
                self.render_json(&mut value)?;
                (
                    Some("application/json"),
                    Bytes::from(serde_json::to_vec(&value).map_err(|_| Failure::InvalidConfig)?),
                )
            }
            PortalRequestBody::Raw { content_type, content } => {
                (Some(content_type.as_str()), Bytes::from(self.render(content)?))
            }
        };
        if let Some(kind) = content_type
            && !request.headers.keys().any(|k| k.eq_ignore_ascii_case("content-type"))
        {
            builder = builder.header(header::CONTENT_TYPE, kind);
        }
        builder.body(bytes).map_err(|_| Failure::InvalidConfig)
    }

    pub fn extract(
        &mut self,
        name: &str,
        fields: &BTreeMap<String, PortalExtract>,
        response: &Response<Bytes>,
    ) -> Result<(), Failure> {
        let mut extracted = BTreeMap::new();
        for (key, source) in fields {
            let value = match source {
                PortalExtract::LocationQuery { key } => {
                    let location = response
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|v| v.to_str().ok())
                        .ok_or(Failure::Retry)?;
                    // Only decode the query, including for relative Locations.
                    let query = location
                        .split('#')
                        .next()
                        .and_then(|s| s.split_once('?'))
                        .ok_or(Failure::Retry)?
                        .1;
                    form_urlencoded::parse(query.as_bytes())
                        .find(|(k, _)| k == key)
                        .map(|(_, v)| v.into_owned())
                }
                PortalExtract::Header { name } => {
                    response.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_owned)
                }
                PortalExtract::Json { path } => {
                    let json: Value =
                        serde_json::from_slice(response.body()).map_err(|_| Failure::Retry)?;
                    match json.pointer(path) {
                        Some(Value::String(s)) => Some(s.clone()),
                        Some(v @ (Value::Bool(_) | Value::Number(_))) => Some(v.to_string()),
                        _ => None,
                    }
                }
            }
            .ok_or(Failure::Retry)?;
            if value.len() > 8192 {
                return Err(Failure::Retry);
            }
            extracted.insert(format!("{name}.{key}"), value);
        }
        self.0.extend(extracted);
        Ok(())
    }

    pub async fn execute(
        &mut self,
        client: &WanHttpClient,
        step: &PortalHttpStep,
    ) -> Result<(), Failure> {
        let response =
            client.request(self.build(&step.request)?).await.map_err(|_| Failure::Retry)?;
        if matches!(response.status().as_u16(), 401 | 403)
            || step.rejected.as_ref().is_some_and(|rule| matches_response(rule, &response))
        {
            return Err(Failure::Rejected);
        }
        if !step.expect.as_ref().map_or_else(
            || response.status().is_success(),
            |rule| matches_response(rule, &response),
        ) {
            return Err(Failure::Retry);
        }
        self.extract(&step.name, &step.extract, &response)
    }
}

pub(super) fn matches_response(rule: &PortalResponseMatch, response: &Response<Bytes>) -> bool {
    match rule {
        PortalResponseMatch::Status { code } => response.status().as_u16() == *code,
        PortalResponseMatch::BodyContains { text } => {
            std::str::from_utf8(response.body()).is_ok_and(|s| s.contains(text))
        }
        PortalResponseMatch::JsonEq { path, value } => {
            serde_json::from_slice::<Value>(response.body())
                .is_ok_and(|json| json.pointer(path) == Some(value))
        }
    }
}
