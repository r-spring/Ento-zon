//! Strict Protocol 2 JSON Lines framing codec with duplicate-key rejection,
//! nesting-depth ceiling, integer bounds, and float rejection.

use crate::types::{CoreError, MAX_COUNT, MAX_FRAME_BYTES, MAX_NESTING_DEPTH, MAX_SIGNED, MIN_SIGNED};
use serde::de::{DeserializeSeed, Deserializer, Error as DeError, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::fmt;

#[must_use]
pub(crate) const fn is_valid_frame_len(len: usize) -> bool {
    len > 0 && len <= MAX_FRAME_BYTES
}

#[must_use]
pub(crate) const fn can_descend(remaining: usize) -> Option<usize> {
    remaining.checked_sub(1)
}

#[must_use]
pub(crate) const fn is_valid_u64(n: u64) -> bool {
    n <= MAX_COUNT
}

#[must_use]
pub(crate) const fn is_valid_i64(n: i64) -> bool {
    n >= MIN_SIGNED && n <= MAX_SIGNED
}

/// Strictly decodes a single JSON object frame, rejecting oversized input,
/// embedded newlines, invalid UTF-8, floats, out-of-range integers, nesting
/// deeper than `MAX_NESTING_DEPTH`, trailing tokens, and duplicate keys at
/// every depth (including escaped Unicode aliases).
pub fn decode_frame_no_dups(bytes: &[u8]) -> Result<Value, CoreError> {
    if bytes.is_empty() {
        return Err(CoreError::Malformed("empty_frame".to_owned()));
    }
    if !is_valid_frame_len(bytes.len()) {
        return Err(CoreError::Resource("frame_too_large".to_owned()));
    }
    let body = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    if body.contains(&b'\n') {
        return Err(CoreError::Malformed("multiple_frames".to_owned()));
    }
    let mut parser = serde_json::Deserializer::from_slice(body);
    let value = Depth(MAX_NESTING_DEPTH)
        .deserialize(&mut parser)
        .map_err(|_| CoreError::Malformed("invalid_frame_json".to_owned()))?;
    if !value.is_object() || parser.end().is_err() {
        return Err(CoreError::Malformed("expected_single_object".to_owned()));
    }
    Ok(value)
}

/// Encodes a JSON value as a compact LF-terminated frame within `MAX_FRAME_BYTES`.
pub fn encode_frame(val: &Value) -> Result<Vec<u8>, CoreError> {
    let mut bytes = serde_json::to_vec(val)
        .map_err(|_| CoreError::Malformed("encode_failed".to_owned()))?;
    if bytes.len() >= MAX_FRAME_BYTES {
        return Err(CoreError::Resource("frame_too_large".to_owned()));
    }
    bytes.push(b'\n');
    Ok(bytes)
}

struct Depth(usize);

impl<'de> DeserializeSeed<'de> for Depth {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, parser: D) -> Result<Value, D::Error> {
        parser.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Depth {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a strict protocol JSON value")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut input: A) -> Result<Value, A::Error> {
        let next = can_descend(self.0)
            .ok_or_else(|| A::Error::custom("nesting_depth_exceeded"))?;
        let mut values = Map::new();
        while let Some(key) = input.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(A::Error::custom("duplicate_key"));
            }
            values.insert(key, input.next_value_seed(Depth(next))?);
        }
        Ok(Value::Object(values))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut input: A) -> Result<Value, A::Error> {
        let next = can_descend(self.0)
            .ok_or_else(|| A::Error::custom("nesting_depth_exceeded"))?;
        let mut values = Vec::new();
        while let Some(item) = input.next_element_seed(Depth(next))? {
            values.push(item);
        }
        Ok(Value::Array(values))
    }

    fn visit_u64<E: DeError>(self, n: u64) -> Result<Value, E> {
        if !is_valid_u64(n) {
            return Err(E::custom("integer_out_of_range"));
        }
        Ok(Value::from(n))
    }

    fn visit_i64<E: DeError>(self, n: i64) -> Result<Value, E> {
        if !is_valid_i64(n) {
            return Err(E::custom("integer_out_of_range"));
        }
        Ok(Value::from(n))
    }

    fn visit_str<E: DeError>(self, s: &str) -> Result<Value, E> {
        Ok(Value::from(s))
    }

    fn visit_bool<E: DeError>(self, value: bool) -> Result<Value, E> {
        Ok(Value::Bool(value))
    }

    fn visit_unit<E: DeError>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn frame_and_depth_ceilings() {
        let len: usize = kani::any();
        assert_eq!(is_valid_frame_len(len), len > 0 && len <= MAX_FRAME_BYTES);

        let depth: usize = kani::any();
        match can_descend(depth) {
            Some(next) => {
                assert!(depth > 0);
                assert_eq!(next, depth - 1);
            }
            None => assert_eq!(depth, 0),
        }

        let u: u64 = kani::any();
        assert_eq!(is_valid_u64(u), u <= MAX_COUNT);

        let i: i64 = kani::any();
        assert_eq!(is_valid_i64(i), i >= MIN_SIGNED && i <= MAX_SIGNED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rejects_duplicate_keys_unicode_aliases_and_limits() -> Result<(), Box<dyn std::error::Error>> {
        assert!(decode_frame_no_dups(br#"{"a":1,"a":2}"#).is_err());
        assert!(decode_frame_no_dups(br#"{"nested":{"x":1,"\u0078":2}}"#).is_err());
        assert!(decode_frame_no_dups(br#"{"n":1.5}"#).is_err());
        assert!(decode_frame_no_dups(br#"{"n":9007199254740992}"#).is_err());
        assert!(decode_frame_no_dups(br#"{"n":-9007199254740992}"#).is_err());
        assert!(decode_frame_no_dups(b"[]").is_err());
        assert!(decode_frame_no_dups(b"{}\n{}\n").is_err());
        assert!(decode_frame_no_dups(b"").is_err());

        let ok_depth = format!("{{\"k\":{}0{}}}\n", "[".repeat(23), "]".repeat(23));
        assert!(decode_frame_no_dups(ok_depth.as_bytes()).is_ok());

        let too_deep = format!("{{\"k\":{}0{}}}\n", "[".repeat(24), "]".repeat(24));
        assert!(decode_frame_no_dups(too_deep.as_bytes()).is_err());

        let mut exact = vec![b' '; MAX_FRAME_BYTES - 3];
        exact.extend_from_slice(b"{}\n");
        assert_eq!(decode_frame_no_dups(&exact)?, json!({}));

        exact.insert(0, b' ');
        assert!(matches!(decode_frame_no_dups(&exact), Err(CoreError::Resource(_))));

        let encoded = encode_frame(&json!({"ok": true, "n": -1}))?;
        assert_eq!(encoded.last(), Some(&b'\n'));
        assert_eq!(decode_frame_no_dups(&encoded)?, json!({"ok": true, "n": -1}));
        assert!(matches!(
            encode_frame(&json!({"pad": "x".repeat(MAX_FRAME_BYTES)})),
            Err(CoreError::Resource(_))
        ));
        Ok(())
    }
}
