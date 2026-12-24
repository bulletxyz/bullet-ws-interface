// Keep `deprecated` allowed inside this module so serde's derived impls for the legacy
// `ORDER.*` variants compile cleanly under `-D warnings`; downstream callers still warn.
#![allow(deprecated)]

#[cfg(feature = "schemars")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::RequestId;

/// Parameters for a transaction submission.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct OrderParams {
    /// Base64-encoded signed transaction bytes.
    pub tx: String,
}

/// Messages sent from client to server (Binance-style).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(tag = "method", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ClientMessage {
    #[serde(alias = "subscribe")]
    Subscribe {
        id: Option<RequestId>,
        #[serde(default)]
        params: Vec<String>,
    },

    #[serde(alias = "unsubscribe")]
    Unsubscribe {
        id: Option<RequestId>,
        #[serde(default)]
        params: Vec<String>,
    },

    #[serde(alias = "list_subscriptions")]
    ListSubscriptions { id: Option<RequestId> },

    #[serde(alias = "ping")]
    Ping { id: Option<RequestId> },

    /// Submit a signed transaction; the server dispatches on its decoded action.
    #[serde(alias = "submit")]
    Submit {
        id: Option<RequestId>,
        params: OrderParams,
    },

    /// Legacy alias for `SUBMIT`.
    #[deprecated(
        since = "0.3.0",
        note = "use `ClientMessage::Submit`; the action is decoded from the signed tx"
    )]
    #[serde(alias = "order.place", rename = "ORDER.PLACE")]
    OrderPlace {
        id: Option<RequestId>,
        params: OrderParams,
    },

    /// Legacy alias for `SUBMIT`.
    #[deprecated(
        since = "0.3.0",
        note = "use `ClientMessage::Submit`; the action is decoded from the signed tx"
    )]
    #[serde(alias = "order.cancel", rename = "ORDER.CANCEL")]
    OrderCancel {
        id: Option<RequestId>,
        params: OrderParams,
    },

    /// Legacy alias for `SUBMIT`.
    #[deprecated(
        since = "0.3.0",
        note = "use `ClientMessage::Submit`; the action is decoded from the signed tx"
    )]
    #[serde(alias = "order.amend", alias = "order.modify", rename = "ORDER.AMEND")]
    OrderAmend {
        id: Option<RequestId>,
        params: OrderParams,
    },

    /// Legacy alias for `SUBMIT`.
    #[deprecated(
        since = "0.3.0",
        note = "use `ClientMessage::Submit`; the action is decoded from the signed tx"
    )]
    #[serde(alias = "order.cancelAll", rename = "ORDER.CANCEL_ALL")]
    OrderCancelAll {
        id: Option<RequestId>,
        params: OrderParams,
    },
}

impl ClientMessage {
    pub fn subscribe(
        id: Option<RequestId>,
        params: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self::Subscribe {
            id,
            params: params.into_iter().map(Into::into).collect(),
        }
    }

    pub fn unsubscribe(
        id: Option<RequestId>,
        params: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self::Unsubscribe {
            id,
            params: params.into_iter().map(Into::into).collect(),
        }
    }

    pub fn list_subscriptions(id: Option<RequestId>) -> Self {
        Self::ListSubscriptions { id }
    }

    pub fn ping(id: Option<RequestId>) -> Self {
        Self::Ping { id }
    }

    pub fn submit(id: Option<RequestId>, tx: impl Into<String>) -> Self {
        Self::Submit {
            id,
            params: OrderParams { tx: tx.into() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submit_serializes_with_screaming_method() {
        let msg = ClientMessage::submit(Some(RequestId::from(7u64)), "deadbeef");
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(
            json,
            r#"{"method":"SUBMIT","id":7,"params":{"tx":"deadbeef"}}"#
        );
    }

    #[test]
    fn submit_accepts_lowercase_alias() {
        let json = r#"{"method":"submit","id":7,"params":{"tx":"deadbeef"}}"#;
        let msg: ClientMessage = serde_json::from_str(json).unwrap();
        assert!(matches!(msg, ClientMessage::Submit { .. }));
    }

    #[test]
    fn deprecated_order_place_still_round_trips() {
        let json = r#"{"method":"ORDER.PLACE","id":1,"params":{"tx":"abc"}}"#;
        let msg: ClientMessage = serde_json::from_str(json).unwrap();
        assert!(matches!(msg, ClientMessage::OrderPlace { .. }));
    }
}
