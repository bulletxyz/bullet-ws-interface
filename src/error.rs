use std::error::Error;
use std::fmt;

#[cfg(feature = "schemars")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use strum::Display;

/// Error codes aligned with Binance API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Display)]
#[repr(i32)]
pub enum ErrorCode {
    // general errors
    #[strum(serialize = "Unknown error")]
    Unknown = -1000,
    #[strum(serialize = "Disconnected")]
    Disconnected = -1001,
    #[strum(serialize = "Unauthorized")]
    Unauthorized = -1002,
    #[strum(serialize = "Too many requests")]
    TooManyRequests = -1003,
    #[strum(serialize = "Unexpected response")]
    UnexpectedResponse = -1006,
    #[strum(serialize = "Timeout")]
    Timeout = -1007,
    #[strum(serialize = "Unknown order")]
    UnknownOrder = -1014,
    #[strum(serialize = "Too many orders")]
    TooManyOrders = -1015,
    #[strum(serialize = "Service unavailable")]
    ServiceUnavailable = -1016,
    #[strum(serialize = "Unsupported operation")]
    UnsupportedOperation = -1020,
    #[strum(serialize = "Invalid timestamp")]
    InvalidTimestamp = -1021,
    #[strum(serialize = "Invalid signature")]
    InvalidSignature = -1022,
    #[strum(serialize = "Mandatory parameter missing")]
    MandatoryParamMissing = -1102,
    #[strum(serialize = "Bad precision")]
    BadPrecision = -1111,
    #[strum(serialize = "Invalid order type")]
    InvalidOrderType = -1116,
    #[strum(serialize = "Invalid side")]
    InvalidSide = -1117,
    #[strum(serialize = "Invalid symbol")]
    InvalidSymbol = -1122,

    // custom error for when address is not passed or invalid
    #[strum(serialize = "Invalid user address")]
    InvalidUserAddress = -1123,

    // order errors
    #[strum(serialize = "New order rejected")]
    NewOrderRejected = -2010,
    #[strum(serialize = "Cancel rejected")]
    CancelRejected = -2011,
    #[strum(serialize = "No such order")]
    NoSuchOrder = -2013,
    #[strum(serialize = "API key format invalid")]
    ApiKeyFormatInvalid = -2014,
    #[strum(serialize = "Invalid API key/IP/permissions")]
    InvalidApiKeyIpPermissions = -2015,
    #[strum(serialize = "Order would immediately trigger")]
    OrderWouldTrigger = -2021,

    // subscription errors (custom codes)
    #[strum(serialize = "Invalid subscription format")]
    InvalidSubscriptionFormat = -1004,
    #[strum(serialize = "Symbol not found")]
    SymbolNotFound = -1005,
    #[strum(serialize = "Validation error")]
    ValidationError = -1008,
    #[strum(serialize = "Subscription already exists")]
    SubscriptionExists = -1010,

    // server errors (internal)
    #[strum(serialize = "Client not found")]
    ClientNotFound = -4001,
    #[strum(serialize = "Could not send message")]
    CouldNotSendMessage = -4002,
}

impl ErrorCode {
    /// Every defined error code variant.
    pub const ALL: &[ErrorCode] = &[
        Self::Unknown,
        Self::Disconnected,
        Self::Unauthorized,
        Self::TooManyRequests,
        Self::InvalidSubscriptionFormat,
        Self::SymbolNotFound,
        Self::UnexpectedResponse,
        Self::Timeout,
        Self::ValidationError,
        Self::SubscriptionExists,
        Self::UnknownOrder,
        Self::TooManyOrders,
        Self::ServiceUnavailable,
        Self::UnsupportedOperation,
        Self::InvalidTimestamp,
        Self::InvalidSignature,
        Self::MandatoryParamMissing,
        Self::BadPrecision,
        Self::InvalidOrderType,
        Self::InvalidSide,
        Self::InvalidSymbol,
        Self::InvalidUserAddress,
        Self::NewOrderRejected,
        Self::CancelRejected,
        Self::NoSuchOrder,
        Self::ApiKeyFormatInvalid,
        Self::InvalidApiKeyIpPermissions,
        Self::OrderWouldTrigger,
        Self::ClientNotFound,
        Self::CouldNotSendMessage,
    ];

    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for ErrorCode {
    type Error = i32;

    fn try_from(code: i32) -> Result<Self, Self::Error> {
        Ok(match code {
            -1000 => Self::Unknown,
            -1001 => Self::Disconnected,
            -1002 => Self::Unauthorized,
            -1003 => Self::TooManyRequests,
            -1004 => Self::InvalidSubscriptionFormat,
            -1005 => Self::SymbolNotFound,
            -1006 => Self::UnexpectedResponse,
            -1007 => Self::Timeout,
            -1008 => Self::ValidationError,
            -1010 => Self::SubscriptionExists,
            -1014 => Self::UnknownOrder,
            -1015 => Self::TooManyOrders,
            -1016 => Self::ServiceUnavailable,
            -1020 => Self::UnsupportedOperation,
            -1021 => Self::InvalidTimestamp,
            -1022 => Self::InvalidSignature,
            -1102 => Self::MandatoryParamMissing,
            -1111 => Self::BadPrecision,
            -1116 => Self::InvalidOrderType,
            -1117 => Self::InvalidSide,
            -1122 => Self::InvalidSymbol,
            -1123 => Self::InvalidUserAddress,
            -2010 => Self::NewOrderRejected,
            -2011 => Self::CancelRejected,
            -2013 => Self::NoSuchOrder,
            -2014 => Self::ApiKeyFormatInvalid,
            -2015 => Self::InvalidApiKeyIpPermissions,
            -2021 => Self::OrderWouldTrigger,
            -4001 => Self::ClientNotFound,
            -4002 => Self::CouldNotSendMessage,
            other => return Err(other),
        })
    }
}

impl Serialize for ErrorCode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i32(self.as_i32())
    }
}

impl<'de> Deserialize<'de> for ErrorCode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let code = i32::deserialize(deserializer)?;
        Ok(Self::try_from(code).unwrap_or(Self::Unknown))
    }
}

#[cfg(feature = "schemars")]
impl JsonSchema for ErrorCode {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ErrorCode".into()
    }

    fn json_schema(_gen: &mut SchemaGenerator) -> Schema {
        let codes: Vec<i32> = Self::ALL.iter().map(|code| code.as_i32()).collect();
        json_schema!({
            "type": "integer",
            "format": "int32",
            "enum": codes
        })
    }
}

/// WebSocket error for both internal handling and client responses.
/// Serializes as `{"param": "...", "code": N, "msg": "..."}` for JSON responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct WSError {
    #[serde(skip_serializing_if = "Option::is_none")]
    param: Option<String>,
    code: ErrorCode,
    #[serde(rename = "msg")]
    message: String,
}

impl Error for WSError {}

impl fmt::Display for WSError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl WSError {
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            message: code.to_string(),
            param: None,
        }
    }

    pub fn with_message(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            param: None,
        }
    }

    /// Create error with param context (for atomic batch failures).
    pub fn with_param(
        code: ErrorCode,
        param: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            param: Some(param.into()),
        }
    }

    pub fn error_code(&self) -> ErrorCode {
        self.code
    }

    pub fn code(&self) -> i32 {
        self.code.as_i32()
    }

    pub fn param(&self) -> Option<&str> {
        self.param.as_deref()
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn invalid_request(msg: impl Into<String>) -> Self {
        Self::with_message(ErrorCode::ValidationError, msg)
    }

    pub fn invalid_subscription(msg: impl Into<String>) -> Self {
        Self::with_message(ErrorCode::InvalidSubscriptionFormat, msg)
    }

    pub fn invalid_subscription_with_param(
        param: impl Into<String>,
        msg: impl Into<String>,
    ) -> Self {
        Self::with_param(ErrorCode::InvalidSubscriptionFormat, param, msg)
    }

    pub fn symbol_not_found(symbol: &str) -> Self {
        Self::with_param(
            ErrorCode::InvalidSymbol,
            symbol,
            format!("symbol not found: {symbol}"),
        )
    }

    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self::with_message(ErrorCode::Unauthorized, msg)
    }

    pub fn unauthorized_with_param(param: impl Into<String>, msg: impl Into<String>) -> Self {
        Self::with_param(ErrorCode::Unauthorized, param, msg)
    }

    pub fn subscription_exists(param: impl Into<String>) -> Self {
        Self::with_param(
            ErrorCode::SubscriptionExists,
            param,
            "subscription already exists",
        )
    }

    pub fn mandatory_param_missing(msg: impl Into<String>) -> Self {
        Self::with_message(ErrorCode::MandatoryParamMissing, msg)
    }

    pub fn server_busy(msg: impl Into<String>) -> Self {
        Self::with_message(ErrorCode::Disconnected, msg)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn error_code_all_round_trips_and_has_unique_codes() {
        let mut seen = HashSet::new();
        for &code in ErrorCode::ALL {
            assert!(seen.insert(code.as_i32()), "duplicate code {code:?}");
            assert_eq!(ErrorCode::try_from(code.as_i32()), Ok(code));
            let json = serde_json::to_string(&code).unwrap();
            assert_eq!(serde_json::from_str::<ErrorCode>(&json).unwrap(), code);
        }
        assert_eq!(ErrorCode::try_from(-9999), Err(-9999));
        assert_eq!(
            serde_json::from_str::<ErrorCode>("-9999").unwrap(),
            ErrorCode::Unknown
        );
    }
}
