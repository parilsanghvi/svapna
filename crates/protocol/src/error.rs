//! JSON-RPC error codes (W4).

/// Every error code the daemon sends: JSON-RPC's set plus svapna's range (P1.1 W4, P1.2 S37).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    /// -32700: the line is not valid JSON, not UTF-8, or too long.
    ParseError,
    /// -32600: not a valid request (also: a batch, or a second hello).
    InvalidRequest,
    /// -32601: no such method.
    MethodNotFound,
    /// -32602: the params are missing or malformed.
    InvalidParams,
    /// -32603: the daemon failed internally.
    InternalError,
    /// -32001: the first message was not `daemon.hello`.
    HandshakeRequired,
    /// -32002: the token was wrong or missing.
    HandshakeRejected,
    /// -32003: the protocol versions differ.
    ProtocolMismatch,
    /// -32004: the caller is a process svapna started (P2.4 C1).
    CallerRefused,
    /// -32005: `daemon.shutdown` with `replace` was refused.
    ReplaceRefused,
    /// -32010: a store file is damaged, too new or locked; see `data.reason`, `data.file` (P1.2 S37).
    StoreDamaged,
    /// -32011: a memory method was refused; see `data.reason` (M4 ER1).
    MemoryRefused,
    /// -32012: a dream method was refused; see `data.reason` (V2.5 D10a SM1).
    DreamRefused,
}

impl ErrorCode {
    /// Every code, in the order above.
    pub const ALL: [Self; 13] = [
        Self::ParseError,
        Self::InvalidRequest,
        Self::MethodNotFound,
        Self::InvalidParams,
        Self::InternalError,
        Self::HandshakeRequired,
        Self::HandshakeRejected,
        Self::ProtocolMismatch,
        Self::CallerRefused,
        Self::ReplaceRefused,
        Self::StoreDamaged,
        Self::MemoryRefused,
        Self::DreamRefused,
    ];

    /// The numeric code on the wire.
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::ParseError => -32700,
            Self::InvalidRequest => -32600,
            Self::MethodNotFound => -32601,
            Self::InvalidParams => -32602,
            Self::InternalError => -32603,
            Self::HandshakeRequired => -32001,
            Self::HandshakeRejected => -32002,
            Self::ProtocolMismatch => -32003,
            Self::CallerRefused => -32004,
            Self::ReplaceRefused => -32005,
            Self::StoreDamaged => -32010,
            Self::MemoryRefused => -32011,
            Self::DreamRefused => -32012,
        }
    }

    /// The code for a wire value, if it is one of these.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.code() == code)
    }

    /// The fixed `message` text. It never contains request params (W4).
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::ParseError => "Parse error",
            Self::InvalidRequest => "Invalid request",
            Self::MethodNotFound => "Method not found",
            Self::InvalidParams => "Invalid params",
            Self::InternalError => "Internal error",
            Self::HandshakeRequired => "Handshake required",
            Self::HandshakeRejected => "Handshake rejected",
            Self::ProtocolMismatch => "Protocol version mismatch",
            Self::CallerRefused => "Caller refused",
            Self::ReplaceRefused => "Replace refused",
            Self::StoreDamaged => "Store damaged",
            Self::MemoryRefused => "Memory refused",
            Self::DreamRefused => "Dream refused",
        }
    }
}
