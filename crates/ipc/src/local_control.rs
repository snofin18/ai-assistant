//! Closed authenticated local-control carrier for supervised helper processes.
//!
//! This module owns only the transport shape approved by ADR-0115: the channel
//! identifier, request identifier, bounded UTF-8 JSON object payload, capability
//! negotiation, direction checks, and request/response correlation. Excel helper
//! message semantics and journal state remain owned by the helper layer.
//!
//! The transport tracker is deliberately not a dispatcher. It accepts no handler
//! name, command, raw bytes, or arbitrary channel and can therefore carry only the
//! current closed `excel_save_helper_v1` service.

use std::fmt;

#[cfg(windows)]
use std::collections::BTreeSet;

use assistant_protocol::{Capability, CapabilityStability};
use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(windows)]
use crate::WireMessage;
use crate::{IpcError, IpcResult};

/// Capability ID negotiated before any local-control message is accepted.
pub const LOCAL_CONTROL_EXCEL_SAVE_HELPER_V1: &str = "local_control.excel_save_helper_v1";

/// Maximum request identifier size in bytes.
pub const MAX_LOCAL_CONTROL_REQUEST_ID_BYTES: usize = 64;

/// Maximum compact UTF-8 JSON payload size in bytes.
pub const MAX_LOCAL_CONTROL_PAYLOAD_BYTES: usize = 256 * 1024;

const LOCAL_CONTROL_CAPABILITY_VERSION: &str = "1.0.0";
#[cfg(windows)]
const MAX_PENDING_LOCAL_CONTROL_REQUESTS: usize = 16;

/// Closed local-control service channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LocalControlChannel {
    /// Excel save helper protocol version 1.
    ExcelSaveHelperV1,
}

impl LocalControlChannel {
    /// Return the stable wire identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExcelSaveHelperV1 => "excel_save_helper_v1",
        }
    }
}

impl fmt::Display for LocalControlChannel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Validated local-control request identifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct LocalControlRequestId(String);

impl LocalControlRequestId {
    /// Parse a non-empty request ID no larger than 64 bytes.
    ///
    /// Only ASCII letters, digits, `-`, and `_` are accepted.
    ///
    /// # Errors
    /// Returns [`IpcError::Serialization`] when the identifier is empty, too
    /// large, or contains a character outside the closed ASCII alphabet.
    pub fn parse(value: impl Into<String>) -> IpcResult<Self> {
        let value = value.into();
        if value.is_empty()
            || value.len() > MAX_LOCAL_CONTROL_REQUEST_ID_BYTES
            || value
                .bytes()
                .any(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
        {
            return Err(local_control_validation(
                "request_id must be 1..=64 ASCII alphanumeric, '-' or '_' bytes",
            ));
        }
        Ok(Self(value))
    }

    /// Borrow the validated identifier.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for LocalControlRequestId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for LocalControlRequestId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(de::Error::custom)
    }
}

/// Validated UTF-8 JSON object payload no larger than 256 KiB compactly encoded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct LocalControlPayload(Value);

impl LocalControlPayload {
    /// Validate and wrap a JSON object payload.
    ///
    /// # Errors
    /// Returns [`IpcError::Serialization`] for non-object values, serialization
    /// failures, or payloads larger than 256 KiB when compactly encoded.
    pub fn new(value: Value) -> IpcResult<Self> {
        if !value.is_object() {
            return Err(local_control_validation(
                "local-control payload must be a JSON object",
            ));
        }
        let encoded = serde_json::to_vec(&value).map_err(|error| IpcError::Serialization {
            message: error.to_string(),
        })?;
        if encoded.len() > MAX_LOCAL_CONTROL_PAYLOAD_BYTES {
            return Err(local_control_validation(format!(
                "local-control payload is {} bytes; maximum is {MAX_LOCAL_CONTROL_PAYLOAD_BYTES}",
                encoded.len()
            )));
        }
        Ok(Self(value))
    }

    /// Borrow the validated JSON object.
    #[must_use]
    pub const fn as_value(&self) -> &Value {
        &self.0
    }
}

impl<'de> Deserialize<'de> for LocalControlPayload {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        Self::new(value).map_err(de::Error::custom)
    }
}

/// Client-to-server local-control request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct LocalControlRequest {
    /// Closed service channel.
    pub channel: LocalControlChannel,
    /// Unique request identity; the helper payload must not repeat it.
    pub request_id: LocalControlRequestId,
    /// Opaque helper business payload.
    pub payload: LocalControlPayload,
}

impl LocalControlRequest {
    /// Create a request from already validated components.
    #[must_use]
    pub const fn new(
        channel: LocalControlChannel,
        request_id: LocalControlRequestId,
        payload: LocalControlPayload,
    ) -> Self {
        Self {
            channel,
            request_id,
            payload,
        }
    }
}

/// Server-to-client local-control response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct LocalControlResponse {
    /// Closed service channel.
    pub channel: LocalControlChannel,
    /// Request identity being answered.
    pub request_id: LocalControlRequestId,
    /// Opaque helper business payload.
    pub payload: LocalControlPayload,
}

impl LocalControlResponse {
    /// Create a response from already validated components.
    #[must_use]
    pub const fn new(
        channel: LocalControlChannel,
        request_id: LocalControlRequestId,
        payload: LocalControlPayload,
    ) -> Self {
        Self {
            channel,
            request_id,
            payload,
        }
    }

    /// Validate that this response answers `request`.
    ///
    /// # Errors
    /// Returns [`IpcError::Serialization`] when the channel or request ID does
    /// not exactly match the request.
    pub fn validate_for_request(&self, request: &LocalControlRequest) -> IpcResult<()> {
        if self.channel != request.channel || self.request_id != request.request_id {
            return Err(local_control_validation(
                "local-control response does not match request channel/request_id",
            ));
        }
        Ok(())
    }
}

/// Build the capability descriptor required for Excel helper local-control.
///
/// The protocol type is `#[non_exhaustive]`, so construction is routed through
/// its generated serde contract rather than duplicating protocol fields here.
///
/// # Errors
/// Returns [`IpcError::Serialization`] if the generated capability contract no
/// longer accepts the descriptor.
pub fn local_control_excel_save_helper_capability() -> IpcResult<Capability> {
    serde_json::from_value(serde_json::json!({
        "id": LOCAL_CONTROL_EXCEL_SAVE_HELPER_V1,
        "description": "Authenticated Excel save-helper local-control channel.",
        "stability": "experimental",
        "version": LOCAL_CONTROL_CAPABILITY_VERSION,
    }))
    .map_err(|error| IpcError::Serialization {
        message: error.to_string(),
    })
}

/// Return whether both hello sides advertised the exact local-control capability.
///
/// Duplicate IDs, a missing side, missing/mismatched stability, or a
/// missing/mismatched version all fail closed to `false`.
#[must_use]
pub fn local_control_excel_save_helper_is_negotiated(
    client_capabilities: &[Capability],
    server_capabilities: &[Capability],
) -> bool {
    capability_offer(client_capabilities) == CapabilityOffer::Supported
        && capability_offer(server_capabilities) == CapabilityOffer::Supported
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CapabilityOffer {
    Absent,
    Supported,
    Unsupported,
}

fn capability_offer(capabilities: &[Capability]) -> CapabilityOffer {
    let mut matching = capabilities
        .iter()
        .filter(|capability| capability.id == LOCAL_CONTROL_EXCEL_SAVE_HELPER_V1);
    let Some(capability) = matching.next() else {
        return CapabilityOffer::Absent;
    };
    if matching.next().is_some() {
        return CapabilityOffer::Unsupported;
    }
    if capability.version.as_deref() == Some(LOCAL_CONTROL_CAPABILITY_VERSION)
        && capability.stability == Some(CapabilityStability::Experimental)
    {
        CapabilityOffer::Supported
    } else {
        CapabilityOffer::Unsupported
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(windows)]
/// Connection role used by the local-control direction gate.
pub enum LocalControlTransportRole {
    /// Client sends requests and receives responses.
    Client,
    /// Server receives requests and sends responses.
    Server,
}

/// Per-connection local-control phase, direction, and correlation tracker.
///
/// The tracker stores only capability offers and at most 16 outstanding request
/// IDs. It never stores the payload, tool envelope, UI envelope, or OS handle.
#[derive(Debug)]
#[cfg(windows)]
pub struct LocalControlTransportState {
    role: LocalControlTransportRole,
    client_hello_seen: bool,
    server_hello_seen: bool,
    client_offer: CapabilityOffer,
    server_offer: CapabilityOffer,
    pending_requests: BTreeSet<String>,
}

#[cfg(windows)]
impl LocalControlTransportState {
    pub(crate) const fn client() -> Self {
        Self {
            role: LocalControlTransportRole::Client,
            client_hello_seen: false,
            server_hello_seen: false,
            client_offer: CapabilityOffer::Absent,
            server_offer: CapabilityOffer::Absent,
            pending_requests: BTreeSet::new(),
        }
    }

    pub(crate) const fn server() -> Self {
        Self {
            role: LocalControlTransportRole::Server,
            client_hello_seen: false,
            server_hello_seen: false,
            client_offer: CapabilityOffer::Absent,
            server_offer: CapabilityOffer::Absent,
            pending_requests: BTreeSet::new(),
        }
    }

    pub(crate) fn reset(&mut self, is_server: bool) {
        *self = if is_server {
            Self::server()
        } else {
            Self::client()
        };
    }

    pub(crate) fn complete_authenticated_handshake(
        &mut self,
        client_capabilities: &[Capability],
        server_capabilities: &[Capability],
    ) -> IpcResult<()> {
        if self.client_hello_seen || self.server_hello_seen {
            return Err(IpcError::UnexpectedMessage {
                expected: "one authenticated hello exchange per connection",
                actual: "RepeatedHandshake",
            });
        }
        self.client_hello_seen = true;
        self.server_hello_seen = true;
        self.client_offer = capability_offer(client_capabilities);
        self.server_offer = capability_offer(server_capabilities);
        Ok(())
    }

    pub(crate) fn check_outbound(&self, message: &WireMessage) -> IpcResult<()> {
        match message {
            WireMessage::LocalControlRequest(request) => {
                self.ensure_client_to_server("outbound", message.kind())?;
                self.ensure_enabled()?;
                self.ensure_request_can_be_tracked(&request.request_id, request.channel)
            }
            WireMessage::LocalControlResponse(response) => {
                self.ensure_server_to_client("outbound", message.kind())?;
                self.ensure_enabled()?;
                self.ensure_response_matches(&response.request_id, response.channel)
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn commit_outbound(&mut self, message: &WireMessage) {
        match message {
            WireMessage::LocalControlRequest(request) => {
                self.pending_requests.insert(request.request_id.to_string());
            }
            WireMessage::LocalControlResponse(response) => {
                self.pending_requests.remove(response.request_id.as_str());
            }
            _ => {}
        }
    }

    pub(crate) fn check_inbound(&self, message: &WireMessage) -> IpcResult<()> {
        match message {
            WireMessage::LocalControlRequest(request) => {
                self.ensure_client_to_server("inbound", message.kind())?;
                self.ensure_enabled()?;
                self.ensure_request_can_be_tracked(&request.request_id, request.channel)
            }
            WireMessage::LocalControlResponse(response) => {
                self.ensure_server_to_client("inbound", message.kind())?;
                self.ensure_enabled()?;
                self.ensure_response_matches(&response.request_id, response.channel)
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn commit_inbound(&mut self, message: &WireMessage) {
        match message {
            WireMessage::LocalControlRequest(request) => {
                self.pending_requests.insert(request.request_id.to_string());
            }
            WireMessage::LocalControlResponse(response) => {
                self.pending_requests.remove(response.request_id.as_str());
            }
            _ => {}
        }
    }

    fn ensure_enabled(&self) -> IpcResult<()> {
        if self.client_hello_seen
            && self.server_hello_seen
            && self.client_offer == CapabilityOffer::Supported
            && self.server_offer == CapabilityOffer::Supported
        {
            Ok(())
        } else {
            Err(IpcError::UnexpectedMessage {
                expected: "local-control after ServerHello and capability negotiation",
                actual: "LocalControl",
            })
        }
    }

    fn ensure_client_to_server(
        &self,
        direction: &'static str,
        kind: &'static str,
    ) -> IpcResult<()> {
        let valid = matches!(
            (self.role, direction),
            (LocalControlTransportRole::Client, "outbound")
                | (LocalControlTransportRole::Server, "inbound")
        );
        if valid {
            Ok(())
        } else {
            Err(IpcError::UnexpectedMessage {
                expected: "LocalControlRequest only from client to server",
                actual: kind,
            })
        }
    }

    fn ensure_server_to_client(
        &self,
        direction: &'static str,
        kind: &'static str,
    ) -> IpcResult<()> {
        let valid = matches!(
            (self.role, direction),
            (LocalControlTransportRole::Server, "outbound")
                | (LocalControlTransportRole::Client, "inbound")
        );
        if valid {
            Ok(())
        } else {
            Err(IpcError::UnexpectedMessage {
                expected: "LocalControlResponse only from server to client",
                actual: kind,
            })
        }
    }

    fn ensure_request_can_be_tracked(
        &self,
        request_id: &LocalControlRequestId,
        channel: LocalControlChannel,
    ) -> IpcResult<()> {
        if self.pending_requests.contains(request_id.as_str()) {
            return Err(local_control_validation(
                "local-control request_id is already pending",
            ));
        }
        if self.pending_requests.len() >= MAX_PENDING_LOCAL_CONTROL_REQUESTS {
            return Err(local_control_validation(
                "too many pending local-control requests",
            ));
        }
        if channel != LocalControlChannel::ExcelSaveHelperV1 {
            return Err(local_control_validation(
                "local-control channel is not enabled",
            ));
        }
        Ok(())
    }

    fn ensure_response_matches(
        &self,
        request_id: &LocalControlRequestId,
        channel: LocalControlChannel,
    ) -> IpcResult<()> {
        if channel == LocalControlChannel::ExcelSaveHelperV1
            && self.pending_requests.contains(request_id.as_str())
        {
            Ok(())
        } else {
            Err(local_control_validation(
                "local-control response request_id/channel does not match a pending request",
            ))
        }
    }
}

fn local_control_validation(message: impl Into<String>) -> IpcError {
    IpcError::Serialization {
        message: message.into(),
    }
}

#[cfg(test)]
#[path = "local_control_tests.rs"]
mod tests;
