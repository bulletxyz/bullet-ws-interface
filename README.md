# bullet-ws-interface

Shared WebSocket wire types for the Bullet Trading API.

Includes client request frames (`ClientMessage`, `Topic`), server message envelopes
(`ServerMessage`, `TaggedMessage`, `OrderResultMessage`), error types (`ErrorCode`, `WSError`),
and typed `Decimal` market-data and order-update payloads.

Enable the optional `schemars` feature for JSON Schema generation.
