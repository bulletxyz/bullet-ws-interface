use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use rust_decimal::Decimal;
#[cfg(feature = "schemars")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as DeError, IgnoredAny, SeqAccess, Visitor};
use serde::ser::{Error as SerError, SerializeTuple};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use strum::AsRefStr;

use crate::{OrderResultMessage, RequestId, WSError};

/// Client order ID (`u64`).
pub type ClientOrderId = u64;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub enum MessageType {
    #[serde(rename = "s")]
    Snapshot,
    #[serde(rename = "u")]
    Update,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DataMessage {
    pub channel: String,
    pub symbol: String,
    /// Event time (µs).
    #[serde(rename = "E")]
    pub event_time: u64,
    #[serde(rename = "mt")]
    pub msg_type: MessageType,
    pub data: Value,
}

/// Status message for connection lifecycle events.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct StatusMessage {
    /// Event time (µs).
    #[serde(rename = "E")]
    pub event_time: u64,
    pub status: String,
    pub client_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct PongMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
    /// Event time (µs).
    #[serde(rename = "E")]
    pub event_time: u64,
}

/// Error message from the server.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ErrorMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
    /// Event time (µs).
    #[serde(rename = "E")]
    pub event_time: u64,
    pub error: WSError,
}

/// Generic success envelope returned for `subscribe` and `unsubscribe`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct MethodResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
    /// Event time (µs).
    #[serde(rename = "E")]
    pub event_time: u64,
    pub result: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(transparent)]
pub struct SubscribeOk(pub MethodResult);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(transparent)]
pub struct UnsubscribeOk(pub MethodResult);

/// Response to a `list_subscriptions` client request.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct ListSubscriptionsMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<RequestId>,
    /// Event time (µs).
    #[serde(rename = "E")]
    pub event_time: u64,
    pub result: Vec<String>,
}

/// Price level encoded on the wire as `[price, quantity]` decimal strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceLevel(pub Decimal, pub Decimal);

impl PriceLevel {
    pub const fn new(price: Decimal, qty: Decimal) -> Self {
        Self(price, qty)
    }

    pub const fn price(self) -> Decimal {
        self.0
    }

    pub const fn qty(self) -> Decimal {
        self.1
    }
}

impl Serialize for PriceLevel {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut tuple = serializer.serialize_tuple(2)?;
        tuple.serialize_element(&self.0.to_string())?;
        tuple.serialize_element(&self.1.to_string())?;
        tuple.end()
    }
}

struct DecimalStr(Decimal);

impl<'de> Deserialize<'de> for DecimalStr {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DecimalStrVisitor;

        impl Visitor<'_> for DecimalStrVisitor {
            type Value = Decimal;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a decimal string")
            }

            fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
                Decimal::from_str(value).map_err(DeError::custom)
            }
        }

        deserializer.deserialize_str(DecimalStrVisitor).map(Self)
    }
}

impl<'de> Deserialize<'de> for PriceLevel {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PriceLevelVisitor;

        impl<'de> Visitor<'de> for PriceLevelVisitor {
            type Value = PriceLevel;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a 2-element array of decimal strings [price, qty]")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let price = seq
                    .next_element::<DecimalStr>()?
                    .ok_or_else(|| DeError::invalid_length(0, &self))?;
                let qty = seq
                    .next_element::<DecimalStr>()?
                    .ok_or_else(|| DeError::invalid_length(1, &self))?;
                if seq.next_element::<IgnoredAny>()?.is_some() {
                    return Err(DeError::invalid_length(3, &self));
                }
                Ok(PriceLevel(price.0, qty.0))
            }
        }

        deserializer.deserialize_seq(PriceLevelVisitor)
    }
}

#[cfg(feature = "schemars")]
impl JsonSchema for PriceLevel {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PriceLevel".into()
    }

    fn json_schema(_gen: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "array",
            "prefixItems": [
                { "type": "string" },
                { "type": "string" }
            ],
            "minItems": 2,
            "maxItems": 2,
            "items": false
        })
    }
}

/// Binance-compatible depth update message.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct DepthUpdate {
    #[serde(rename = "e")]
    pub event_type: String,
    #[serde(rename = "E")]
    pub event_time: u64,
    #[serde(rename = "T")]
    pub transaction_time: u64,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "U")]
    pub first_update_id: u64,
    #[serde(rename = "u")]
    pub last_update_id: u64,
    #[serde(rename = "pu")]
    pub prev_update_id: u64,
    #[serde(rename = "b")]
    pub bids: Vec<PriceLevel>,
    #[serde(rename = "a")]
    pub asks: Vec<PriceLevel>,
    #[serde(rename = "mt")]
    pub msg_type: MessageType,
}

/// AggTrade message; deprecated DEX-specific placeholder fields remain optional strings/scalars.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct AggTradeMessage {
    #[serde(rename = "e")]
    pub event_type: String,
    #[serde(rename = "E")]
    pub event_time: u64,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "a")]
    pub agg_trade_id: u64,
    #[serde(rename = "p")]
    pub price: Decimal,
    #[serde(rename = "q")]
    pub quantity: Decimal,
    #[serde(rename = "f")]
    pub first_trade_id: u64,
    #[serde(rename = "l")]
    pub last_trade_id: u64,
    #[serde(rename = "T")]
    pub trade_time: u64,
    #[serde(rename = "m")]
    pub is_buyer_maker: bool,
    #[serde(rename = "th")]
    pub tx_hash: String,
    #[serde(rename = "ua", default, skip_serializing_if = "Option::is_none")]
    pub user_address: Option<String>,
    #[serde(rename = "oi", default, skip_serializing_if = "Option::is_none")]
    pub order_id: Option<u64>,
    #[serde(rename = "mk", default, skip_serializing_if = "Option::is_none")]
    pub is_maker: Option<bool>,
    #[serde(rename = "ff", default, skip_serializing_if = "Option::is_none")]
    pub is_full_fill: Option<bool>,
    #[serde(rename = "lq", default, skip_serializing_if = "Option::is_none")]
    pub is_liquidation: Option<bool>,
    #[serde(rename = "fe", default, skip_serializing_if = "Option::is_none")]
    pub fee: Option<String>,
    #[serde(rename = "nf", default, skip_serializing_if = "Option::is_none")]
    pub net_fee: Option<String>,
    #[serde(rename = "fa", default, skip_serializing_if = "Option::is_none")]
    pub fee_asset: Option<String>,
    #[serde(rename = "co", default, skip_serializing_if = "Option::is_none")]
    pub client_order_id: Option<ClientOrderId>,
    #[serde(rename = "sd", default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    #[serde(rename = "ft", default, skip_serializing_if = "Option::is_none")]
    pub fill_type: Option<String>,
    #[serde(rename = "z", default, skip_serializing_if = "Option::is_none")]
    pub cumulative_filled_size: Option<String>,
    #[serde(rename = "Z", default, skip_serializing_if = "Option::is_none")]
    pub cumulative_filled_cot: Option<String>,
    #[serde(rename = "rs", default, skip_serializing_if = "Option::is_none")]
    pub remaining_size: Option<String>,
}

/// Binance-compatible bookTicker (BBO) message.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct BookTickerMessage {
    #[serde(rename = "e")]
    pub event_type: String,
    #[serde(rename = "u")]
    pub update_id: u64,
    #[serde(rename = "E")]
    pub event_time: u64,
    #[serde(rename = "T")]
    pub transaction_time: u64,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "b")]
    pub best_bid_price: Decimal,
    #[serde(rename = "B")]
    pub best_bid_qty: Decimal,
    #[serde(rename = "a")]
    pub best_ask_price: Decimal,
    #[serde(rename = "A")]
    pub best_ask_qty: Decimal,
    #[serde(rename = "mt")]
    pub msg_type: MessageType,
}

/// Binance-compatible forceOrder message for liquidation trades.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct ForceOrderMessage {
    #[serde(rename = "e")]
    pub event_type: String,
    #[serde(rename = "E")]
    pub event_time: u64,
    #[serde(rename = "o")]
    pub order: ForceOrderDetails,
}

/// Order details within a `ForceOrderMessage`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct ForceOrderDetails {
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "S")]
    pub side: String,
    #[serde(rename = "o")]
    pub order_type: String,
    #[serde(rename = "f")]
    pub time_in_force: String,
    #[serde(rename = "q", default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<Decimal>,
    #[serde(rename = "z", default, skip_serializing_if = "Option::is_none")]
    pub filled_qty: Option<Decimal>,
    #[serde(rename = "p")]
    pub price: Decimal,
    #[serde(rename = "ap")]
    pub avg_price: Decimal,
    #[serde(rename = "X")]
    pub status: String,
    #[serde(rename = "l")]
    pub last_filled_qty: Decimal,
    #[serde(rename = "T")]
    pub trade_time: u64,
    #[serde(rename = "th")]
    pub tx_hash: String,
    #[serde(rename = "ua")]
    pub user_address: String,
    #[serde(rename = "oi")]
    pub order_id: u64,
    #[serde(rename = "ti")]
    pub trade_id: u64,
}

/// Binance-compatible markPrice message.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct MarkPriceMessage {
    #[serde(rename = "e")]
    pub event_type: String,
    #[serde(rename = "E")]
    pub event_time: u64,
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "p")]
    pub mark_price: Decimal,
    #[serde(rename = "i")]
    pub index_price: Decimal,
    #[serde(rename = "P", default, skip_serializing_if = "Option::is_none")]
    pub estimated_settle_price: Option<Decimal>,
    #[serde(rename = "r")]
    pub funding_rate: Decimal,
    #[serde(rename = "T", default, skip_serializing_if = "Option::is_none")]
    pub next_funding_time: Option<u64>,
    #[serde(rename = "th", default, skip_serializing_if = "Option::is_none")]
    pub tx_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_execution_timestamp_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_event_number: Option<String>,
}

/// User order update message (Binance `ORDER_TRADE_UPDATE` style).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct OrderUpdateMessage {
    #[serde(rename = "e")]
    pub event_type: String,
    #[serde(rename = "E")]
    pub event_time: u64,
    #[serde(rename = "o")]
    pub order: OrderUpdateData,
}

/// Common fields for all order update events.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct OrderUpdateCommon {
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "i")]
    pub order_id: u64,
    #[serde(rename = "co", default, skip_serializing_if = "Option::is_none")]
    pub client_order_id: Option<ClientOrderId>,
    #[serde(rename = "X")]
    pub status: String,
    #[serde(rename = "x")]
    pub execution_type: String,
    #[serde(rename = "T")]
    pub transaction_time: u64,
    #[serde(rename = "th")]
    pub tx_hash: String,
    #[serde(rename = "ua", default, skip_serializing_if = "Option::is_none")]
    pub user_address: Option<String>,
}

/// Order data for `NEW` order placement.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct PlaceOrderData {
    #[serde(flatten)]
    pub common: OrderUpdateCommon,
    #[serde(rename = "S")]
    pub side: String,
    #[serde(rename = "o")]
    pub order_type: String,
    #[serde(rename = "f")]
    pub time_in_force: String,
    #[serde(rename = "p")]
    pub price: Decimal,
    #[serde(rename = "q")]
    pub quantity: Decimal,
}

/// Order data for `CANCELED` orders.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct CancelOrderData {
    #[serde(flatten)]
    pub common: OrderUpdateCommon,
}

/// Order data for `TRADE` fills.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct TradeFillData {
    #[serde(flatten)]
    pub common: OrderUpdateCommon,
    #[serde(rename = "S")]
    pub side: String,
    #[serde(rename = "p", default, skip_serializing_if = "Option::is_none")]
    pub price: Option<Decimal>,
    #[serde(rename = "ap", default, skip_serializing_if = "Option::is_none")]
    pub avg_price: Option<Decimal>,
    #[serde(rename = "q", default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<Decimal>,
    #[serde(rename = "l")]
    pub last_filled_qty: Decimal,
    #[serde(rename = "L")]
    pub last_filled_price: Decimal,
    #[serde(rename = "n")]
    pub commission: Decimal,
    #[serde(rename = "N")]
    pub commission_asset: String,
    #[serde(rename = "m")]
    pub is_maker: bool,
    #[serde(rename = "isDegen", default)]
    pub is_degen: bool,
    #[serde(rename = "t")]
    pub trade_id: u64,
    #[serde(rename = "rp")]
    pub realized_pnl: Decimal,
    #[serde(rename = "ft", default, skip_serializing_if = "Option::is_none")]
    pub fill_type: Option<String>,
    #[serde(rename = "z", default, skip_serializing_if = "Option::is_none")]
    pub cumulative_filled_size: Option<Decimal>,
    #[serde(rename = "Z", default, skip_serializing_if = "Option::is_none")]
    pub cumulative_filled_cot: Option<Decimal>,
    #[serde(rename = "rs", default, skip_serializing_if = "Option::is_none")]
    pub remaining_size: Option<Decimal>,
}

/// Order update payload, dispatched by `x` (`"TRADE"`, `"NEW"`, `"CANCELED"`).
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(untagged)]
pub enum OrderUpdateData {
    TradeFill(Box<TradeFillData>),
    PlaceOrder(PlaceOrderData),
    Cancel(CancelOrderData),
}

impl<'de> Deserialize<'de> for OrderUpdateData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let Some(obj) = value.as_object() else {
            return Err(DeError::custom(
                "order update payload must be a JSON object",
            ));
        };
        match obj.get("x").and_then(Value::as_str) {
            Some("TRADE") => serde_json::from_value(value)
                .map(|fill| Self::TradeFill(Box::new(fill)))
                .map_err(DeError::custom),
            Some("NEW") => serde_json::from_value(value)
                .map(Self::PlaceOrder)
                .map_err(DeError::custom),
            Some("CANCELED") => serde_json::from_value(value)
                .map(Self::Cancel)
                .map_err(DeError::custom),
            other => Err(DeError::custom(format!(
                "unknown order update execution type: {other:?}"
            ))),
        }
    }
}

impl OrderUpdateData {
    pub fn common(&self) -> &OrderUpdateCommon {
        match self {
            Self::TradeFill(fill) => &fill.common,
            Self::PlaceOrder(place) => &place.common,
            Self::Cancel(cancel) => &cancel.common,
        }
    }
}

/// Event type of a market status message.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub enum MarketStatusEventType {
    #[serde(rename = "marketStatusUpdate")]
    MarketStatusUpdate,
}

/// One market entry in a `MarketStatusMessage`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct MarketStatusEntry {
    #[serde(rename = "s")]
    pub symbol: String,
    #[serde(rename = "i")]
    pub market_id: u16,
    #[serde(rename = "st")]
    pub status: String,
    #[serde(rename = "ps", default, skip_serializing_if = "Option::is_none")]
    pub previous_status: Option<String>,
    #[serde(rename = "ch", default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
}

/// Market status feed (`!marketStatus@arr`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub struct MarketStatusMessage {
    #[serde(rename = "e")]
    pub event_type: MarketStatusEventType,
    /// Event time (µs).
    #[serde(rename = "E")]
    pub event_time: u64,
    #[serde(rename = "mt")]
    pub msg_type: MessageType,
    #[serde(rename = "m")]
    pub markets: Vec<MarketStatusEntry>,
}

/// Completed Degen position payload matching the REST history response.
/// Nullable fields omit `skip_serializing_if` so `None` serializes as JSON `null`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct CompletedDegenPosition {
    pub id: String,
    pub address: String,
    pub market_id: u16,
    pub asset: String,
    pub direction: String,
    pub size: Decimal,
    pub entry_price: Decimal,
    pub exit_price: Decimal,
    pub wager: Decimal,
    pub realized_pnl: Decimal,
    pub fee: Decimal,
    pub total_payout: Decimal,
    pub bonus_paid: Option<Decimal>,
    pub credit_margin: Option<Decimal>,
    pub cash_margin: Option<Decimal>,
    pub credit_return: Option<Decimal>,
    pub credit_loss: Option<Decimal>,
    pub cash_payout: Option<Decimal>,
    pub status: String,
    pub close_reason: String,
    pub liquidation_type: Option<String>,
    pub opened_timestamp_micros: i64,
    pub closed_timestamp_micros: i64,
    pub hold_time_micros: u64,
    pub closing_tx_hash: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub enum DegenPositionCompletedEventType {
    #[serde(rename = "degenPositionCompleted")]
    DegenPositionCompleted,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DegenPositionCompletedMessage {
    #[serde(rename = "e")]
    pub event_type: DegenPositionCompletedEventType,
    #[serde(rename = "E")]
    pub event_time: u64,
    pub sequence: String,
    pub position: CompletedDegenPosition,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub enum DegenPositionsChangedEventType {
    #[serde(rename = "degenPositionsChanged")]
    DegenPositionsChanged,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DegenPositionsChangedMessage {
    #[serde(rename = "e")]
    pub event_type: DegenPositionsChangedEventType,
    #[serde(rename = "E")]
    pub event_time: u64,
    pub sequence: String,
    pub market_id: u16,
    pub symbol: String,
    pub base_asset_id: u16,
    pub base_asset: String,
    pub change: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub enum DegenResultEventType {
    #[serde(rename = "degenResult")]
    DegenResult,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DegenResultMessage {
    #[serde(rename = "e")]
    pub event_type: DegenResultEventType,
    #[serde(rename = "E")]
    pub event_time: u64,
    pub sequence: String,
    pub opened_timestamp_micros: i64,
    pub closed_timestamp_micros: i64,
    pub size: Decimal,
    pub entry_price: Decimal,
    pub exit_price: Decimal,
    pub realized_pnl: Decimal,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roi_percent: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wager: Option<Decimal>,
    pub close_reason: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
pub enum DegenPriceEventType {
    #[serde(rename = "degenPrice")]
    DegenPrice,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "schemars", derive(JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct DegenPriceMessage {
    #[serde(rename = "e")]
    pub event_type: DegenPriceEventType,
    #[serde(rename = "E")]
    pub event_time: u64,
    pub symbol: String,
    pub run: String,
    pub price: Decimal,
    pub publish_timestamp_micros: u64,
    pub execution_timestamp_micros: u64,
}

/// Control messages tagged by `"e"`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, AsRefStr)]
#[strum(serialize_all = "camelCase")]
#[serde(tag = "e", rename_all = "snake_case")]
pub enum TaggedMessage {
    Status(StatusMessage),
    Data(DataMessage),
    Pong(PongMessage),
    Error(ErrorMessage),
    Subscribe(MethodResult),
    Unsubscribe(MethodResult),
    ListSubscriptions(ListSubscriptionsMessage),
}

/// All possible server-to-client WebSocket messages.
#[derive(Clone, Debug, PartialEq, AsRefStr)]
#[strum(serialize_all = "camelCase")]
pub enum ServerMessage {
    Tagged(TaggedMessage),
    DepthUpdate(DepthUpdate),
    AggTrade(AggTradeMessage),
    BookTicker(BookTickerMessage),
    MarkPrice(MarkPriceMessage),
    ForceOrder(ForceOrderMessage),
    OrderUpdate(OrderUpdateMessage),
    MarketStatus(MarketStatusMessage),
    DegenPositionsChanged(DegenPositionsChangedMessage),
    DegenPositionCompleted(DegenPositionCompletedMessage),
    DegenResult(DegenResultMessage),
    DegenPrice(DegenPriceMessage),
    OrderResult(OrderResultMessage),
    Error(ErrorMessage),
    Unknown(String, String),
}

#[derive(Deserialize)]
struct EventPeek<'a> {
    #[serde(default, borrow)]
    e: Option<Cow<'a, str>>,
    #[serde(default)]
    results: Option<IgnoredAny>,
    #[serde(default)]
    error: Option<IgnoredAny>,
}

impl ServerMessage {
    /// Parse a JSON message directly into its typed variant without buffering a DOM `Value`.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let peek: EventPeek<'_> = serde_json::from_slice(bytes)?;
        match peek.e.as_deref() {
            Some(
                "status" | "data" | "pong" | "error" | "subscribe" | "unsubscribe"
                | "list_subscriptions",
            ) => serde_json::from_slice(bytes).map(Self::Tagged),
            Some("depthUpdate") => serde_json::from_slice(bytes).map(Self::DepthUpdate),
            Some("aggTrade") => serde_json::from_slice(bytes).map(Self::AggTrade),
            Some("bookTicker") => serde_json::from_slice(bytes).map(Self::BookTicker),
            Some("markPriceUpdate") => serde_json::from_slice(bytes).map(Self::MarkPrice),
            Some("liquidation") => serde_json::from_slice(bytes).map(Self::ForceOrder),
            Some("orderTradeUpdate") => serde_json::from_slice(bytes).map(Self::OrderUpdate),
            Some("marketStatusUpdate") => serde_json::from_slice(bytes).map(Self::MarketStatus),
            Some("degenPositionsChanged") => {
                serde_json::from_slice(bytes).map(Self::DegenPositionsChanged)
            }
            Some("degenPositionCompleted") => {
                serde_json::from_slice(bytes).map(Self::DegenPositionCompleted)
            }
            Some("degenResult") => serde_json::from_slice(bytes).map(Self::DegenResult),
            Some("degenPrice") => serde_json::from_slice(bytes).map(Self::DegenPrice),
            tag if tag.is_some_and(is_legacy_order_tag) || peek.results.is_some() => {
                serde_json::from_slice(bytes).map(Self::OrderResult)
            }
            None if peek.error.is_some() => serde_json::from_slice(bytes).map(Self::Error),
            Some(tag) => Err(DeError::custom(format!(
                "unknown server message event: {tag}"
            ))),
            None => Err(DeError::custom("unrecognized server message")),
        }
    }

    pub fn from_json_str(s: &str) -> Result<Self, serde_json::Error> {
        Self::from_json_bytes(s.as_bytes())
    }

    pub fn is_error(&self) -> bool {
        self.as_error().is_some()
    }

    pub fn as_error(&self) -> Option<&ErrorMessage> {
        match self {
            Self::Tagged(TaggedMessage::Error(err)) | Self::Error(err) => Some(err),
            _ => None,
        }
    }

    pub fn request_id(&self) -> Option<RequestId> {
        match self {
            Self::Tagged(msg) => match msg {
                TaggedMessage::Pong(m) => m.id,
                TaggedMessage::Error(m) => m.id,
                TaggedMessage::Subscribe(m) | TaggedMessage::Unsubscribe(m) => m.id,
                TaggedMessage::ListSubscriptions(m) => m.id,
                TaggedMessage::Status(_) | TaggedMessage::Data(_) => None,
            },
            Self::OrderResult(m) => m.id,
            Self::Error(m) => m.id,
            _ => None,
        }
    }
}

impl Serialize for ServerMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Tagged(msg) => msg.serialize(serializer),
            Self::DepthUpdate(msg) => msg.serialize(serializer),
            Self::AggTrade(msg) => msg.serialize(serializer),
            Self::BookTicker(msg) => msg.serialize(serializer),
            Self::MarkPrice(msg) => msg.serialize(serializer),
            Self::ForceOrder(msg) => msg.serialize(serializer),
            Self::OrderUpdate(msg) => msg.serialize(serializer),
            Self::MarketStatus(msg) => msg.serialize(serializer),
            Self::DegenPositionsChanged(msg) => msg.serialize(serializer),
            Self::DegenPositionCompleted(msg) => msg.serialize(serializer),
            Self::DegenResult(msg) => msg.serialize(serializer),
            Self::DegenPrice(msg) => msg.serialize(serializer),
            Self::OrderResult(msg) => msg.serialize(serializer),
            Self::Error(msg) => msg.serialize(serializer),
            Self::Unknown(_, _) => Err(SerError::custom("cannot serialize ServerMessage::Unknown")),
        }
    }
}

fn is_legacy_order_tag(tag: &str) -> bool {
    matches!(
        tag,
        "order.place"
            | "ORDER.PLACE"
            | "order.cancel"
            | "ORDER.CANCEL"
            | "order.amend"
            | "ORDER.AMEND"
            | "order.modify"
            | "ORDER.MODIFY"
            | "order.cancelAll"
            | "ORDER.CANCEL_ALL"
    )
}

impl<'de> Deserialize<'de> for ServerMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let Some(obj) = value.as_object() else {
            return Err(DeError::custom("server message must be a JSON object"));
        };
        let event_type = obj.get("e").and_then(Value::as_str);

        match event_type {
            Some(
                "status" | "data" | "pong" | "error" | "subscribe" | "unsubscribe"
                | "list_subscriptions",
            ) => serde_json::from_value(value)
                .map(Self::Tagged)
                .map_err(DeError::custom),
            Some("depthUpdate") => serde_json::from_value(value)
                .map(Self::DepthUpdate)
                .map_err(DeError::custom),
            Some("aggTrade") => serde_json::from_value(value)
                .map(Self::AggTrade)
                .map_err(DeError::custom),
            Some("bookTicker") => serde_json::from_value(value)
                .map(Self::BookTicker)
                .map_err(DeError::custom),
            Some("markPriceUpdate") => serde_json::from_value(value)
                .map(Self::MarkPrice)
                .map_err(DeError::custom),
            Some("liquidation") => serde_json::from_value(value)
                .map(Self::ForceOrder)
                .map_err(DeError::custom),
            Some("orderTradeUpdate") => serde_json::from_value(value)
                .map(Self::OrderUpdate)
                .map_err(DeError::custom),
            Some("marketStatusUpdate") => serde_json::from_value(value)
                .map(Self::MarketStatus)
                .map_err(DeError::custom),
            Some("degenPositionsChanged") => serde_json::from_value(value)
                .map(Self::DegenPositionsChanged)
                .map_err(DeError::custom),
            Some("degenPositionCompleted") => serde_json::from_value(value)
                .map(Self::DegenPositionCompleted)
                .map_err(DeError::custom),
            Some("degenResult") => serde_json::from_value(value)
                .map(Self::DegenResult)
                .map_err(DeError::custom),
            Some("degenPrice") => serde_json::from_value(value)
                .map(Self::DegenPrice)
                .map_err(DeError::custom),
            Some(tag) if is_legacy_order_tag(tag) || obj.contains_key("results") => {
                serde_json::from_value(value)
                    .map(Self::OrderResult)
                    .map_err(DeError::custom)
            }
            None if obj.contains_key("results") => serde_json::from_value(value)
                .map(Self::OrderResult)
                .map_err(DeError::custom),
            None if obj.contains_key("error") => serde_json::from_value(value)
                .map(Self::Error)
                .map_err(DeError::custom),
            Some(tag) => Err(DeError::custom(format!(
                "unknown server message event: {tag}"
            ))),
            None => Err(DeError::custom("unrecognized server message")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TxStatus;

    #[test]
    fn subscribe_ok_and_list_subscriptions_round_trip() {
        let wire = r#"{"e":"subscribe","id":1,"E":1779600272876932,"result":"success"}"#;
        let parsed: ServerMessage = serde_json::from_str(wire).unwrap();
        assert!(matches!(
            parsed,
            ServerMessage::Tagged(TaggedMessage::Subscribe(_))
        ));
        assert_eq!(parsed.request_id(), Some(RequestId::from(1)));

        let list = r#"{"e":"list_subscriptions","id":2,"E":1779600273218722,"result":["ETH-USD@aggTrade","BTC-USD@bookTicker"]}"#;
        let parsed: ServerMessage = serde_json::from_str(list).unwrap();
        assert!(matches!(
            parsed,
            ServerMessage::Tagged(TaggedMessage::ListSubscriptions(_))
        ));
    }

    #[test]
    fn price_level_round_trips_string_tuple_and_rejects_numbers() {
        let level: PriceLevel = serde_json::from_str(r#"["50000.00","1.5"]"#).unwrap();
        assert_eq!(level.price().to_string(), "50000.00");
        assert_eq!(level.qty().to_string(), "1.5");
        assert_eq!(
            serde_json::to_string(&level).unwrap(),
            r#"["50000.00","1.5"]"#
        );
        assert!(serde_json::from_str::<PriceLevel>(r#"[50000,1.5]"#).is_err());
        assert!(serde_json::from_str::<PriceLevel>(r#"["50000.00"]"#).is_err());
        assert!(serde_json::from_str::<PriceLevel>(r#"["50000.00","1.5","0"]"#).is_err());
        assert!(serde_json::from_str::<PriceLevel>(r#"["bad","1.5"]"#).is_err());
    }

    #[test]
    fn from_json_bytes_matches_deserialize_across_variants_and_escapes() {
        let cases = [
            r#"{"e":"status","E":1,"status":"connected","clientId":"ws_1"}"#,
            r#"{"e":"data","channel":"foo","symbol":"BTC-USD","E":1,"mt":"s","data":{"k":1}}"#,
            r#"{"e":"pong","id":3,"E":1}"#,
            r#"{"e":"error","id":4,"E":1,"error":{"code":-1004,"msg":"bad"}}"#,
            r#"{"e":"subscribe","id":5,"E":1,"result":"success"}"#,
            r#"{"e":"unsubscribe","id":6,"E":1,"result":"success"}"#,
            r#"{"e":"list_subscriptions","id":7,"E":1,"result":["BTC-USD@aggTrade"]}"#,
            r#"{"e":"depthUpdate","E":1,"T":1,"s":"BTC-USD","U":100,"u":200,"pu":99,"b":[["50000.00","1.5"]],"a":[["50001.00","2.0"]],"mt":"s"}"#,
            r#"{"e":"aggTrade","E":1,"s":"SOL-USD","a":1,"p":"85.65","q":"0.01","f":1,"l":1,"T":1,"m":true,"th":"0x1"}"#,
            r#"{"e":"bookTicker","u":1,"E":1,"T":1,"s":"ETH-USD","b":"3000.00","B":"10.5","a":"3001.00","A":"8.2","mt":"u"}"#,
            r#"{"e":"markPriceUpdate","E":1,"s":"BTC-USD","p":"50000.50","i":"50000.00","r":"0.0001"}"#,
            r#"{"e":"liquidation","E":1,"o":{"s":"BTC-USD","S":"SELL","o":"LIMIT","f":"IOC","p":"49000.00","ap":"49000.00","X":"FILLED","l":"1.0","T":1,"th":"0x1","ua":"0x2","oi":1,"ti":2}}"#,
            r#"{"e":"orderTradeUpdate","E":1,"o":{"s":"BTC-USD","i":13,"X":"CANCELED","x":"CANCELED","T":1,"th":"0x2"}}"#,
            r#"{"e":"marketStatusUpdate","E":1,"mt":"s","m":[{"s":"BTC-USD","i":1,"st":"TRADING"}]}"#,
            r#"{"e":"degenPositionsChanged","E":1,"sequence":"41","marketId":1,"symbol":"BTC-USD","baseAssetId":2,"baseAsset":"BTC","change":"open"}"#,
            r#"{"e":"degenPositionCompleted","E":20,"sequence":"9","position":{"id":"open-tx#1","address":"account","marketId":1,"asset":"BTC","direction":"SHORT","size":"0.01","entryPrice":"80000","exitPrice":"78353.2","wager":"10","realizedPnl":"2","fee":"0.01","totalPayout":"12","bonusPaid":null,"creditMargin":null,"cashMargin":null,"creditReturn":null,"creditLoss":null,"cashPayout":null,"status":"closed","closeReason":"user_close","liquidationType":null,"openedTimestampMicros":10,"closedTimestampMicros":20,"holdTimeMicros":10,"closingTxHash":"0xclose"}}"#,
            r#"{"e":"degenResult","E":1,"sequence":"42","openedTimestampMicros":1,"closedTimestampMicros":2,"size":"0.01","entryPrice":"80000","exitPrice":"78353.2","realizedPnl":"-10.5","closeReason":"degen_liquidation"}"#,
            r#"{"e":"degenPrice","E":1,"symbol":"BTC-USD","run":"123","price":"78353.2","publishTimestampMicros":1,"executionTimestampMicros":2}"#,
            r#"{"e":"User\/PlaceOrders","id":42,"E":1,"results":{"tx_id":"0xtx","status":"processed"}}"#,
            r#"{"e":"order.place","id":9,"E":1,"results":{"tx_id":"0xlegacy","status":"submitted"}}"#,
            r#"{"E":1,"results":{"tx_id":"0xnotyp","status":"submitted"}}"#,
            r#"{"id":2,"E":1,"error":{"code":-2010,"msg":"rejected"}}"#,
        ];

        for wire in cases {
            let from_bytes = ServerMessage::from_json_bytes(wire.as_bytes()).unwrap();
            let from_str = ServerMessage::from_json_str(wire).unwrap();
            let from_value: ServerMessage = serde_json::from_str(wire).unwrap();
            assert_eq!(from_bytes, from_value, "wire: {wire}");
            assert_eq!(from_str, from_value, "wire: {wire}");
        }

        for invalid in [
            r#"{"e":"unknown","E":1}"#,
            r#"{}"#,
            r#"[]"#,
            r#"not json"#,
            r#"{"e":"depthUpdate","E":1,"T":1,"s":"BTC-USD","U":1,"u":1,"pu":0,"b":[[50000,1]],"a":[],"mt":"s"}"#,
        ] {
            assert!(
                ServerMessage::from_json_bytes(invalid.as_bytes()).is_err(),
                "expected error for {invalid}"
            );
        }
    }

    #[test]
    fn agg_trade_keeps_deprecated_placeholders() {
        let wire = r#"{"e":"aggTrade","E":1779600413218736,"s":"SOL-USD","a":13205413,"p":"85.65","q":"0.01","f":13205413,"l":13205413,"T":1779600413211110,"m":true,"th":"0x94764a","ua":"","oi":0,"mk":false,"ff":false,"lq":false,"fe":"0","nf":"0","fa":"","co":0,"sd":"","ft":"","z":"0","Z":"0","rs":"0"}"#;
        let parsed: AggTradeMessage = serde_json::from_str(wire).unwrap();
        assert_eq!(parsed.price.to_string(), "85.65");
        assert_eq!(parsed.quantity.to_string(), "0.01");
        assert_eq!(parsed.user_address.as_deref(), Some(""));
        assert_eq!(parsed.fill_type.as_deref(), Some(""));
    }

    #[test]
    fn trade_fill_and_order_update_common_accessor() {
        let wire = r#"{"e":"orderTradeUpdate","E":1,"o":{"s":"SOL-USD","i":183696108,"X":"FILLED","x":"TRADE","T":1779598581565646,"th":"0x44dd","ua":"","S":"BUY","ap":"85.96","l":"0.1","L":"85.96","n":"0.00275072","N":"USDC","m":false,"isDegen":false,"t":13196983,"rp":"-0.0156","ft":"o","z":"0.1","Z":"8.596","rs":"0"}}"#;
        let parsed: ServerMessage = serde_json::from_str(wire).unwrap();
        let ServerMessage::OrderUpdate(update) = parsed else {
            panic!("expected OrderUpdate");
        };
        assert_eq!(update.order.common().order_id, 183696108);
        assert_eq!(update.order.common().symbol, "SOL-USD");
        assert!(matches!(update.order, OrderUpdateData::TradeFill(_)));

        let malformed_fill = r#"{"e":"orderTradeUpdate","E":1,"o":{"s":"SOL-USD","i":1,"X":"FILLED","x":"TRADE","T":1,"th":"0x1","S":"BUY","L":"bad","l":"0.1","n":"0","N":"USDC","m":true,"t":1,"rp":"0"}}"#;
        assert!(serde_json::from_str::<ServerMessage>(malformed_fill).is_err());
    }

    #[test]
    fn order_result_unifies_submit_and_legacy_tags() {
        for (tag, id, json_id) in [
            ("User/PlaceOrders", Some(42u64), r#""id":42,"#),
            ("User/CancelAndPlaceOrders", Some(7u64), r#""id":7,"#),
            ("order.place", Some(9u64), r#""id":9,"#),
            ("ORDER.CANCEL_ALL", None, ""),
        ] {
            let wire = format!(
                r#"{{"e":"{tag}",{json_id}"E":1706745600000000,"results":{{"tx_id":"0xtx","status":"processed","order_ids":[11],"client_order_ids":[22]}}}}"#
            );
            let msg: ServerMessage = serde_json::from_str(&wire).unwrap();
            assert_eq!(msg.as_ref(), "orderResult");
            assert_eq!(msg.request_id(), id.map(RequestId::from));
            let ServerMessage::OrderResult(result) = msg else {
                panic!("expected OrderResult for {tag}");
            };
            assert_eq!(result.event_type, tag);
            assert_eq!(result.results.status, TxStatus::Processed);
        }
    }

    #[test]
    fn foreign_event_and_untagged_error_dispatch() {
        let foreign =
            r#"{"e":"somethingElse","E":1,"mt":"s","m":[{"s":"BTC-USD","i":1,"st":"TRADING"}]}"#;
        assert!(serde_json::from_str::<ServerMessage>(foreign).is_err());

        let untagged_err = r#"{"id":2,"E":1,"error":{"code":-2010,"msg":"rejected"}}"#;
        let msg: ServerMessage = serde_json::from_str(untagged_err).unwrap();
        assert!(msg.is_error());
        assert_eq!(msg.request_id(), Some(RequestId::from(2)));
        assert!(matches!(msg, ServerMessage::Error(_)));
    }

    #[test]
    fn completed_degen_position_preserves_nulls() {
        let wire = r#"{"e":"degenPositionCompleted","E":20,"sequence":"9","position":{"id":"open-tx#1","address":"account","marketId":1,"asset":"BTC","direction":"SHORT","size":"0.01","entryPrice":"80000","exitPrice":"78353.2","wager":"10","realizedPnl":"2","fee":"0.01","totalPayout":"12","bonusPaid":null,"creditMargin":null,"cashMargin":null,"creditReturn":null,"creditLoss":null,"cashPayout":null,"status":"closed","closeReason":"user_close","liquidationType":null,"openedTimestampMicros":10,"closedTimestampMicros":20,"holdTimeMicros":10,"closingTxHash":"0xclose"}}"#;
        let msg: ServerMessage = serde_json::from_str(wire).unwrap();
        let encoded = serde_json::to_value(&msg).unwrap();
        assert_eq!(encoded["position"]["bonusPaid"], Value::Null);
        assert_eq!(encoded["position"]["liquidationType"], Value::Null);
    }
}
