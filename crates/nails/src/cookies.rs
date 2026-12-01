//! `cookies`, `cookies.signed` and `cookies.encrypted`.

use std::collections::BTreeMap;

use crate::session::{constant_time_eq, sign};

/// Parses a `Cookie:` header into name -> raw (still escaped) value.
pub(crate) fn parse(header: Option<&str>) -> BTreeMap<String, String> {
    header
        .into_iter()
        .flat_map(|h| h.split(';'))
        .filter_map(|pair| {
            let (k, v) = pair.trim().split_once('=')?;
            Some((k.to_string(), unescape(v)))
        })
        .collect()
}

pub(crate) fn escape(value: &str) -> String {
    form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

fn unescape(value: &str) -> String {
    form_urlencoded::parse(format!("v={value}").as_bytes()).next().map(|(_, v)| v.into_owned()).unwrap_or_default()
}

/// The request's cookies plus the ones to set on the response.
pub struct Cookies {
    incoming: BTreeMap<String, String>,
    pub(crate) outgoing: Vec<String>,
    signing_key: [u8; 32],
    encryption_key: [u8; 32],
}

impl Cookies {
    pub(crate) fn new(header: Option<&str>, signing_key: [u8; 32], encryption_key: [u8; 32]) -> Self {
        Self { incoming: parse(header), outgoing: vec![], signing_key, encryption_key }
    }

    /// `cookies[:name]`
    pub fn get(&self, name: &str) -> Option<&str> {
        self.incoming.get(name).map(String::as_str)
    }

    fn write(&mut self, name: &str, raw: &str, extra: &str) {
        self.incoming.insert(name.to_string(), raw.to_string());
        self.outgoing.push(format!("{name}={}; path=/; samesite=lax{extra}", escape(raw)));
    }

    /// `cookies[:name] = value` (lasts for the browser session)
    pub fn set(&mut self, name: &str, value: &str) {
        self.write(name, value, "");
    }

    /// `cookies.permanent[:name] = value` (20 years)
    pub fn permanent(&mut self, name: &str, value: &str) {
        self.write(name, value, "; max-age=630720000");
    }

    /// `cookies.delete(:name)`
    pub fn delete(&mut self, name: &str) {
        self.incoming.remove(name);
        self.outgoing.push(format!("{name}=; path=/; max-age=0; expires=Thu, 01 Jan 1970 00:00:00 GMT"));
    }

    /// `cookies.signed[:name]`: readable by the client, but tamper-proof.
    pub fn signed(&self, name: &str) -> Option<String> {
        let raw = self.get(name)?;
        let (value, sig) = raw.rsplit_once("--")?;
        constant_time_eq(sign(value, &self.signing_key).as_bytes(), sig.as_bytes()).then(|| unescape(value))
    }

    pub fn set_signed(&mut self, name: &str, value: &str) {
        let escaped = escape(value);
        let raw = format!("{escaped}--{}", sign(&escaped, &self.signing_key));
        self.write(name, &raw, "; httponly");
    }

    /// `cookies.encrypted[:name]`: unreadable and tamper-proof.
    pub fn encrypted(&self, name: &str) -> Option<String> {
        let plain = crate::credentials::decrypt_256(self.get(name)?, &self.encryption_key)?;
        String::from_utf8(plain).ok()
    }

    pub fn set_encrypted(&mut self, name: &str, value: &str) {
        let raw = crate::credentials::encrypt_256(value.as_bytes(), &self.encryption_key);
        self.write(name, &raw, "; httponly");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_and_encrypted_round_trip() {
        let mut jar = Cookies::new(None, [1; 32], [2; 32]);
        jar.set_signed("user_id", "42");
        jar.set_encrypted("token", "s3cret value");
        let header: Vec<String> = jar.outgoing.iter().map(|c| c.split(';').next().unwrap().to_string()).collect();
        let header = header.join("; ");
        assert!(!header.contains("s3cret"));

        let next = Cookies::new(Some(&header), [1; 32], [2; 32]);
        assert_eq!(next.signed("user_id").as_deref(), Some("42"));
        assert_eq!(next.encrypted("token").as_deref(), Some("s3cret value"));

        let forged = header.replace("user_id=42", "user_id=1");
        assert_eq!(Cookies::new(Some(&forged), [1; 32], [2; 32]).signed("user_id"), None);
        assert_eq!(Cookies::new(Some(&header), [1; 32], [9; 32]).encrypted("token"), None);
    }
}
