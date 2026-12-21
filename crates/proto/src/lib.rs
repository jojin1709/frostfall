//! Shared versioned JSON protocol between the Frostfall app and the
//! Cloudflare relay (AGENTS.md hard rules 9 & 10).
//!
//! Privacy invariant: messages carry ONLY friend-code social actions
//! (invites, notes, gift trains, snowballs, blocks). Never window titles,
//! app names, or desktop content.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Current wire protocol version.
pub const PROTOCOL_VERSION: u8 = 1;
/// Hard cap on any serialized JSON message (bytes).
pub const MAX_MESSAGE_BYTES: usize = 2048;
/// Hard cap on user-authored text inside notes (Unicode scalar values).
pub const MAX_TEXT_LEN: usize = 200;
/// Exact length of a short-lived friend invite code.
pub const INVITE_CODE_LEN: usize = 6;
/// Lifetime of an invite code in seconds (15 minutes).
pub const INVITE_TTL_SECS: u64 = 15 * 60;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtoError {
    #[error("unsupported protocol version: {0} (expected {PROTOCOL_VERSION})")]
    UnsupportedVersion(u8),
    #[error("message exceeds {MAX_MESSAGE_BYTES} bytes ({0})")]
    MessageTooLarge(usize),
    #[error("invalid invite code (must be {INVITE_CODE_LEN} uppercase alphanumeric chars)")]
    InvalidInviteCode,
    #[error("text exceeds {MAX_TEXT_LEN} characters ({0})")]
    TextTooLong(usize),
    #[error("text must not be empty")]
    EmptyText,
    #[error("invalid json: {0}")]
    Json(String),
}

/// Toy kind sent on a gift train.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GiftKind {
    Snowman,
    Tree,
    Cookie,
}

/// Client-to-relay message envelope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope<T> {
    pub v: u8,
    pub payload: T,
}

impl<T> Envelope<T> {
    pub fn new(payload: T) -> Self {
        Self {
            v: PROTOCOL_VERSION,
            payload,
        }
    }
}

/// Messages sent from the Frostfall desktop app to the relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Request a new short-lived invite code for the caller.
    CreateInvite,
    /// Redeem a friend's invite code to send a pair request.
    PairRequest { code: String },
    /// Accept (or decline) a pending pair request. Mutual acceptance is
    /// required before any social message is routed.
    PairAccept { from_id: String, accept: bool },
    /// Send a short text note to an accepted friend.
    Note { to_id: String, text: String },
    /// Send a gift train animation carrying a toy to an accepted friend.
    GiftTrain { to_id: String, gift: GiftKind },
    /// Throw a snowball onto an accepted friend's screen.
    Snowball { to_id: String, power: u8 },
    /// Block a peer so no further requests or messages can arrive.
    Block { peer_id: String },
    /// Keepalive ping.
    Ping,
}

/// Messages sent from the relay back to a connected client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    InviteCreated { code: String, expires_in_secs: u64 },
    PairRequested { from_id: String },
    PairEstablished { peer_id: String },
    PairDeclined { peer_id: String },
    Note { from_id: String, text: String },
    GiftTrain { from_id: String, gift: GiftKind },
    Snowball { from_id: String, power: u8 },
    Blocked { peer_id: String },
    Error { code: String, message: String },
    Pong,
}

/// Validate a 6-character uppercase alphanumeric invite code.
pub fn validate_invite_code(code: &str) -> Result<(), ProtoError> {
    if code.len() != INVITE_CODE_LEN
        || !code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return Err(ProtoError::InvalidInviteCode);
    }
    Ok(())
}

/// Validate note text (non-empty, capped at `MAX_TEXT_LEN` chars).
pub fn validate_text(text: &str) -> Result<(), ProtoError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(ProtoError::EmptyText);
    }
    let count = trimmed.chars().count();
    if count > MAX_TEXT_LEN {
        return Err(ProtoError::TextTooLong(count));
    }
    Ok(())
}

impl ClientMessage {
    /// Validate message invariants before sending or routing.
    pub fn validate(&self) -> Result<(), ProtoError> {
        match self {
            ClientMessage::PairRequest { code } => validate_invite_code(code),
            ClientMessage::Note { text, .. } => validate_text(text),
            ClientMessage::Snowball { .. }
            | ClientMessage::CreateInvite
            | ClientMessage::PairAccept { .. }
            | ClientMessage::GiftTrain { .. }
            | ClientMessage::Block { .. }
            | ClientMessage::Ping => Ok(()),
        }
    }

    /// Encode a versioned client message, enforcing `MAX_MESSAGE_BYTES`.
    pub fn encode(&self) -> Result<String, ProtoError> {
        self.validate()?;
        let json = serde_json::to_string(&Envelope::new(self))
            .map_err(|e| ProtoError::Json(e.to_string()))?;
        if json.len() > MAX_MESSAGE_BYTES {
            return Err(ProtoError::MessageTooLarge(json.len()));
        }
        Ok(json)
    }

    /// Decode and validate a versioned client message, enforcing size & version.
    pub fn decode(raw: &str) -> Result<Self, ProtoError> {
        if raw.len() > MAX_MESSAGE_BYTES {
            return Err(ProtoError::MessageTooLarge(raw.len()));
        }
        let env: Envelope<ClientMessage> =
            serde_json::from_str(raw).map_err(|e| ProtoError::Json(e.to_string()))?;
        if env.v != PROTOCOL_VERSION {
            return Err(ProtoError::UnsupportedVersion(env.v));
        }
        env.payload.validate()?;
        Ok(env.payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_valid_messages() {
        let msgs = [
            ClientMessage::CreateInvite,
            ClientMessage::PairRequest {
                code: "AB12CD".to_string(),
            },
            ClientMessage::PairAccept {
                from_id: "peer-1".to_string(),
                accept: true,
            },
            ClientMessage::Note {
                to_id: "peer-1".to_string(),
                text: "Merry Christmas!".to_string(),
            },
            ClientMessage::GiftTrain {
                to_id: "peer-1".to_string(),
                gift: GiftKind::Tree,
            },
            ClientMessage::Snowball {
                to_id: "peer-1".to_string(),
                power: 80,
            },
            ClientMessage::Block {
                peer_id: "peer-9".to_string(),
            },
            ClientMessage::Ping,
        ];
        for msg in msgs {
            let encoded = msg.encode().expect("encode should succeed");
            let decoded = ClientMessage::decode(&encoded).expect("decode should succeed");
            assert_eq!(msg, decoded);
        }
    }

    #[test]
    fn rejects_wrong_version() {
        let raw = r#"{"v":99,"payload":{"type":"ping"}}"#;
        assert_eq!(
            ClientMessage::decode(raw),
            Err(ProtoError::UnsupportedVersion(99))
        );
    }

    #[test]
    fn rejects_bad_invite_codes() {
        assert_eq!(
            validate_invite_code("abc123"),
            Err(ProtoError::InvalidInviteCode)
        );
        assert_eq!(
            validate_invite_code("AB12"),
            Err(ProtoError::InvalidInviteCode)
        );
        assert!(validate_invite_code("X9Y8Z7").is_ok());
    }

    #[test]
    fn rejects_empty_and_overlong_text() {
        assert_eq!(validate_text("   "), Err(ProtoError::EmptyText));
        let too_long = "a".repeat(MAX_TEXT_LEN + 1);
        assert_eq!(
            validate_text(&too_long),
            Err(ProtoError::TextTooLong(MAX_TEXT_LEN + 1))
        );
    }

    #[test]
    fn rejects_oversized_messages() {
        let huge = "x".repeat(MAX_MESSAGE_BYTES + 10);
        assert!(matches!(
            ClientMessage::decode(&huge),
            Err(ProtoError::MessageTooLarge(_))
        ));
    }
}
