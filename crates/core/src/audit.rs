//! Audit records and their canonical SHA-256 chain (`phoneserver-smooth/v1`).
//! Pure verification only: no storage, no networking, and metadata must never
//! carry notification or secret content.

use crate::pairing::{Envelope, Error};
use serde_json::Value;

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256, so audit verification needs no new dependency.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, add) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(add);
        }
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    sha256(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// JSON with sorted keys, compact separators and unescaped UTF-8, matching
/// the shared validator's `canonical()` byte for byte.
pub fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()),
        Value::Array(items) => format!("[{}]", items.iter().map(canonical_json).collect::<Vec<_>>().join(",")),
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            let body = entries.iter().map(|(k, v)| format!("{}:{}", serde_json::to_string(k).unwrap_or_default(), canonical_json(v))).collect::<Vec<_>>().join(",");
            format!("{{{body}}}")
        }
    }
}

const CONTENT_KEYS: [&str; 8] = ["body", "title", "text", "content", "message", "secret", "token", "password"];

fn content_free(value: &Value) -> bool {
    match value {
        Value::Object(map) => map.iter().all(|(k, v)| {
            let lower = k.to_ascii_lowercase();
            !CONTENT_KEYS.iter().any(|bad| lower.contains(bad)) && content_free(v)
        }),
        Value::Array(items) => items.iter().all(content_free),
        _ => true,
    }
}

/// One `AuditRecord`: IDs, action and metadata only, never notification text.
#[derive(Clone, Debug, PartialEq)]
pub struct AuditRecord {
    pub audit_id: String,
    pub occurred_at: String,
    pub action: String,
    pub outcome: String,
    pub metadata: Value,
    pub prev_hash: Option<String>,
    pub record_hash: String,
    body: Value,
}

impl AuditRecord {
    pub fn parse(raw: &str) -> Result<AuditRecord, Error> {
        let payload = Envelope::parse(raw, "AuditRecord")?;
        let obj = payload.as_object().ok_or(Error::BadEnvelope)?;
        let text = |key: &'static str| -> Result<String, Error> { obj.get(key).and_then(|v| v.as_str()).map(str::to_owned).ok_or(Error::Missing(key)) };
        let mut body = serde_json::Map::new();
        for (k, v) in obj {
            if k != "record_hash" {
                body.insert(k.clone(), v.clone());
            }
        }
        Ok(AuditRecord {
            audit_id: text("audit_id")?,
            occurred_at: text("occurred_at")?,
            action: text("action")?,
            outcome: text("outcome")?,
            metadata: obj.get("metadata").cloned().unwrap_or(Value::Null),
            prev_hash: obj.get("prev_hash").and_then(|v| v.as_str()).map(str::to_owned),
            record_hash: text("record_hash")?,
            body: Value::Object(body),
        })
    }

    pub fn expected_hash(&self) -> String {
        format!("sha256:{}", sha256_hex(canonical_json(&self.body).as_bytes()))
    }

    /// The record's own hash matches its body and no part of the payload
    /// (not just `metadata`) carries notification or secret content.
    pub fn verified(&self) -> bool {
        self.record_hash == self.expected_hash() && content_free(&self.body)
    }
}

/// Verifies that `next` follows `prev` in the audit chain.
pub fn chain_ok(prev: &AuditRecord, next: &AuditRecord) -> bool {
    prev.verified() && next.verified() && next.prev_hash.as_deref() == Some(prev.record_hash.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUDIT: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/audit_record.json");
    const CHAINED: &str = include_str!("../../../docs/fixtures/phoneserver-smooth/v1/audit_record_chained.json");

    fn mutated(fixture: &str, change: &str, to: &str) -> String {
        assert!(fixture.contains(change), "fixture drifted: {change}");
        fixture.replace(change, to)
    }

    #[test]
    fn sha256_matches_the_standard_vectors() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn golden_audit_records_verify_and_chain() {
        let genesis = AuditRecord::parse(AUDIT).unwrap();
        let chained = AuditRecord::parse(CHAINED).unwrap();
        assert!(genesis.verified());
        assert!(chained.verified());
        assert_eq!(genesis.action, "command.executed");
        assert_eq!(chained.prev_hash.as_deref(), Some(genesis.record_hash.as_str()));
        assert!(chain_ok(&genesis, &chained));
        assert!(!chain_ok(&chained, &genesis));
    }

    #[test]
    fn tampering_breaks_the_hash() {
        // Changing metadata without recomputing record_hash is caught.
        let tampered = mutated(AUDIT, "\"duration_ms\": 4", "\"duration_ms\": 5");
        assert!(!AuditRecord::parse(&tampered).unwrap().verified());
        let wrong_hash = mutated(AUDIT, "03a71cac", "ffffffff");
        assert!(!AuditRecord::parse(&wrong_hash).unwrap().verified());
    }

    #[test]
    fn metadata_never_carries_notification_content() {
        let genesis = AuditRecord::parse(AUDIT).unwrap();
        assert!(content_free(&genesis.metadata));
        // Even with a recomputed valid hash, a body/title in metadata is refused.
        let with_body = mutated(AUDIT, "\"duration_ms\": 4", "\"duration_ms\": 4, \"body\": \"private message\"");
        let mut record = AuditRecord::parse(&with_body).unwrap();
        // Build the matching hash so only the content gate can fail.
        let old_hash = record.record_hash.clone();
        record.record_hash = record.expected_hash();
        let patched = with_body.replace(&old_hash, &record.record_hash);
        let rehashed = AuditRecord::parse(&patched).unwrap();
        assert_eq!(rehashed.record_hash, rehashed.expected_hash());
        assert!(rehashed.metadata.get("body").is_some());
        assert!(!rehashed.verified());
    }

    #[test]
    fn content_outside_metadata_is_also_refused() {
        // A content key placed directly in the payload (not under `metadata`)
        // is hashed into `body`, so checking only `metadata` would leak it.
        let injected = mutated(AUDIT, "\"prev_hash\": null", "\"body\": \"private message\", \"prev_hash\": null");
        let mut record = AuditRecord::parse(&injected).unwrap();
        let old_hash = record.record_hash.clone();
        record.record_hash = record.expected_hash();
        let patched = injected.replace(&old_hash, &record.record_hash);
        let rehashed = AuditRecord::parse(&patched).unwrap();
        assert_eq!(rehashed.record_hash, rehashed.expected_hash());
        assert!(rehashed.body.get("body").is_some());
        assert!(!rehashed.verified());
    }
}
