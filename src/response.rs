//! Server response types for order-submission RPC acks (`SUBMIT` and legacy `ORDER.*`).

#[cfg(feature = "schemars")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::RequestId;

/// Transaction status returned by the sequencer in an order RPC ack.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum TxStatus {
    /// Executed by the sequencer — `order_ids` is populated.
    Processed,
    /// Accepted, will be processed in a subsequent block.
    Published,
    /// Received by the sequencer but not yet published.
    Submitted,
    /// Finalized on-chain.
    Finalized,
    /// Dropped (expired uniqueness, duplicate generation value).
    Dropped,
    /// Status could not be determined, or an unrecognized value was received.
    #[serde(other)]
    Unknown,
}

impl TxStatus {
    #[must_use]
    pub fn is_success(self) -> bool {
        matches!(
            self,
            Self::Processed | Self::Published | Self::Submitted | Self::Finalized
        )
    }
}

/// Inner `results` payload for a successful order RPC ack.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct OrderResultPayload {
    pub tx_id: String,
    pub status: TxStatus,
    #[serde(default)]
    pub order_ids: Vec<u64>,
    #[serde(default)]
    pub client_order_ids: Vec<u64>,
}

/// Result message for an order-submission RPC (`SUBMIT`, or legacy `ORDER.*` methods).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct OrderResultMessage {
    /// Decoded transaction action (e.g. `"User/PlaceOrders"`) or legacy order method.
    #[serde(rename = "e", default, skip_serializing_if = "String::is_empty")]
    pub event_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
    /// Event time (µs).
    #[serde(rename = "E")]
    pub event_time: u64,
    pub results: OrderResultPayload,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_full_payload() {
        let json = r#"{
            "e": "User/PlaceOrders",
            "id": 42,
            "E": 1706745600000000,
            "results": {
                "tx_id": "0xabc123",
                "status": "processed",
                "order_ids": [1, 2],
                "client_order_ids": [100, 101]
            }
        }"#;
        let msg: OrderResultMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.event_type, "User/PlaceOrders");
        assert_eq!(msg.id, Some(RequestId::from(42u64)));
        assert_eq!(msg.event_time, 1_706_745_600_000_000);
        assert_eq!(msg.results.tx_id, "0xabc123");
        assert_eq!(msg.results.status, TxStatus::Processed);
        assert_eq!(msg.results.order_ids, vec![1, 2]);
        assert_eq!(msg.results.client_order_ids, vec![100, 101]);
    }

    #[test]
    fn id_and_event_type_absent_default() {
        let json = r#"{"E":1706745600000000,"results":{"tx_id":"0x1","status":"submitted"}}"#;
        let msg: OrderResultMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.id, None);
        assert!(msg.event_type.is_empty());
        assert!(msg.results.client_order_ids.is_empty());
        let encoded = serde_json::to_value(&msg).unwrap();
        assert!(encoded.get("e").is_none());
        assert!(encoded.get("id").is_none());
    }

    #[test]
    fn unknown_status_is_catch_all() {
        let json = r#"{"id":1,"E":0,"results":{"tx_id":"0x1","status":"pending"}}"#;
        let msg: OrderResultMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.results.status, TxStatus::Unknown);
        assert!(!msg.results.status.is_success());
    }

    #[test]
    fn tx_status_is_success() {
        assert!(TxStatus::Processed.is_success());
        assert!(TxStatus::Published.is_success());
        assert!(TxStatus::Submitted.is_success());
        assert!(TxStatus::Finalized.is_success());
        assert!(!TxStatus::Dropped.is_success());
        assert!(!TxStatus::Unknown.is_success());
    }
}
