//! The JSON-RPC 2.0 envelope (W1, W3).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::ErrorCode;

/// The `jsonrpc` member: always `"2.0"`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum JsonRpcVersion {
    /// JSON-RPC 2.0.
    #[default]
    #[serde(rename = "2.0")]
    V2,
}

/// A request id: a number or a string (W3).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum RequestId {
    /// A numeric id.
    Number(#[ts(type = "number")] i64),
    /// A string id.
    String(String),
}

/// A request: it carries an id and gets exactly one response (W3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Request {
    /// Always `"2.0"`.
    pub jsonrpc: JsonRpcVersion,
    /// The id the response echoes.
    pub id: RequestId,
    /// The method name.
    pub method: String,
    /// The params, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

/// A notification: no id, never answered (W3). The daemon sends events this
/// way; clients' notifications are ignored (K10).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Notification {
    /// Always `"2.0"`.
    pub jsonrpc: JsonRpcVersion,
    /// The notification name.
    pub method: String,
    /// The params, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

/// A successful response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SuccessResponse {
    /// Always `"2.0"`.
    pub jsonrpc: JsonRpcVersion,
    /// The id of the request answered.
    pub id: RequestId,
    /// The result.
    pub result: Value,
}

/// An error response. `id` is null when the request's id could not be read
/// (W2, K12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ErrorResponse {
    /// Always `"2.0"`.
    pub jsonrpc: JsonRpcVersion,
    /// The id of the request answered, or null.
    pub id: Option<RequestId>,
    /// The error.
    pub error: ErrorObject,
}

/// The `error` member of an error response (W4, K13).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ErrorObject {
    /// The error code (see [`ErrorCode`]).
    pub code: i32,
    /// Fixed text for the code; never contains request params.
    pub message: String,
    /// Extra data: for -32003 a `HelloResult`, otherwise absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl ErrorObject {
    /// The error for `code`, with its fixed message and no data.
    #[must_use]
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code: code.code(),
            message: code.message().to_owned(),
            data: None,
        }
    }

    /// The error for `code`, with its fixed message and `data`.
    #[must_use]
    pub fn with_data(code: ErrorCode, data: Value) -> Self {
        Self {
            code: code.code(),
            message: code.message().to_owned(),
            data: Some(data),
        }
    }

    /// The code as an [`ErrorCode`], if it is one svapna defines.
    #[must_use]
    pub fn error_code(&self) -> Option<ErrorCode> {
        ErrorCode::from_code(self.code)
    }
}

/// Any response: success or error.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum Response {
    /// A successful response.
    Success(SuccessResponse),
    /// An error response.
    Error(ErrorResponse),
}

impl Response {
    /// A successful response to `id`.
    #[must_use]
    pub fn success(id: RequestId, result: Value) -> Self {
        Self::Success(SuccessResponse {
            jsonrpc: JsonRpcVersion::V2,
            id,
            result,
        })
    }

    /// An error response to `id` (null when `None`).
    #[must_use]
    pub fn error(id: Option<RequestId>, error: ErrorObject) -> Self {
        Self::Error(ErrorResponse {
            jsonrpc: JsonRpcVersion::V2,
            id,
            error,
        })
    }

    /// The id of the request this answers, if any.
    #[must_use]
    pub fn id(&self) -> Option<&RequestId> {
        match self {
            Self::Success(s) => Some(&s.id),
            Self::Error(e) => e.id.as_ref(),
        }
    }
}
