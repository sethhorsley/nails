//! Cookie store sessions, signed with `secret_key_base` (HMAC-SHA256).
//! Rails also encrypts the cookie; Nails only signs it for now, so don't put
//! secrets in the session.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

#[derive(Clone, Debug, Default)]
pub struct Session {
    data: BTreeMap<String, String>,
    changed: bool,
}

impl Session {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.data.get(key).map(String::as_str)
    }

    pub fn insert(&mut self, key: &str, value: impl Into<String>) {
        self.data.insert(key.to_string(), value.into());
        self.changed = true;
    }

    pub fn remove(&mut self, key: &str) -> Option<String> {
        let v = self.data.remove(key);
        self.changed |= v.is_some();
        v
    }

    /// `reset_session`
    pub fn reset(&mut self) {
        self.data.clear();
        self.changed = true;
    }

    pub(crate) fn changed(&self) -> bool {
        self.changed
    }

    pub(crate) fn csrf_token(&mut self) -> String {
        if let Some(t) = self.get("_csrf_token") {
            return t.to_string();
        }
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        let token = B64.encode(bytes);
        self.insert("_csrf_token", token.clone());
        token
    }

    pub(crate) fn verify_csrf(&self, submitted: Option<&str>) -> bool {
        match (self.get("_csrf_token"), submitted) {
            (Some(expected), Some(given)) => constant_time_eq(expected.as_bytes(), given.as_bytes()),
            _ => false,
        }
    }

    pub(crate) fn load(cookie_header: Option<&str>, name: &str, secret: &[u8]) -> Self {
        let raw = cookie_header.into_iter().flat_map(|h| h.split(';')).find_map(|pair| {
            let (k, v) = pair.trim().split_once('=')?;
            (k == name).then(|| v.to_string())
        });
        let data = raw
            .and_then(|raw| {
                let (payload, sig) = raw.split_once("--")?;
                let expected = sign(payload, secret);
                if !constant_time_eq(expected.as_bytes(), sig.as_bytes()) {
                    return None;
                }
                serde_json::from_slice(&B64.decode(payload).ok()?).ok()
            })
            .unwrap_or_default();
        Self { data, changed: false }
    }

    pub(crate) fn to_cookie(&self, name: &str, secret: &[u8]) -> String {
        let payload = B64.encode(serde_json::to_vec(&self.data).unwrap_or_default());
        let sig = sign(&payload, secret);
        format!("{name}={payload}--{sig}; path=/; httponly; samesite=lax")
    }
}

fn sign(payload: &str, secret: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(payload.as_bytes());
    B64.encode(mac.finalize().into_bytes())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_tamper() {
        let mut s = Session::default();
        s.insert("user_id", "4");
        let cookie = s.to_cookie("_app_session", b"secret");
        let value = cookie.split(';').next().unwrap();
        let loaded = Session::load(Some(value), "_app_session", b"secret");
        assert_eq!(loaded.get("user_id"), Some("4"));
        let wrong_key = Session::load(Some(value), "_app_session", b"other");
        assert_eq!(wrong_key.get("user_id"), None);
    }
}
