//! The numbers of the canonical form. Strata reads a number that no 64-bit integer holds as an
//! `f64`, which keeps about 17 significant digits. When the canonical text of that float is
//! another number than the text of the document, the canonical form keeps the text.

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;
use serde::de::{
    self, DeserializeSeed, Deserializer, EnumAccess, IgnoredAny, MapAccess, SeqAccess,
    VariantAccess, Visitor,
};
use serde_json::Value;
use serde_json::value::RawValue;
use serde_yaml::Value as Yaml;
use serde_yaml::mapping::Entry;
use serde_yaml::value::{Tag, TaggedValue};

use crate::content::canon::{key_text, same_text_keys};

/// The first read of a YAML document: each node as [`Yaml`] holds it.
///
/// It is the read of [`Yaml`] itself, with one more node. The parser gives an integer that 128
/// bits hold and 64 bits do not as an `i128` or a `u128`. The read of [`Yaml`] refuses it.
/// This read gives the float of such an integer, as the parser gives the float of a larger one.
/// [`SecondRead::exact`] then keeps the text of the integer when the float does not hold it.
pub(super) struct FirstRead;

impl<'de> DeserializeSeed<'de> for FirstRead {
    type Value = Yaml;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Yaml, D::Error> {
        deserializer.deserialize_any(FirstRead)
    }
}

impl<'de> Visitor<'de> for FirstRead {
    type Value = Yaml;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("any YAML value")
    }

    fn visit_bool<E: de::Error>(self, b: bool) -> Result<Yaml, E> {
        Ok(Yaml::Bool(b))
    }

    fn visit_i64<E: de::Error>(self, i: i64) -> Result<Yaml, E> {
        Ok(Yaml::Number(i.into()))
    }

    fn visit_u64<E: de::Error>(self, u: u64) -> Result<Yaml, E> {
        Ok(Yaml::Number(u.into()))
    }

    // the cast gives the float that is nearest to the integer, as a parse of its digits does
    fn visit_i128<E: de::Error>(self, i: i128) -> Result<Yaml, E> {
        Ok(Yaml::Number((i as f64).into()))
    }

    fn visit_u128<E: de::Error>(self, u: u128) -> Result<Yaml, E> {
        Ok(Yaml::Number((u as f64).into()))
    }

    fn visit_f64<E: de::Error>(self, f: f64) -> Result<Yaml, E> {
        Ok(Yaml::Number(f.into()))
    }

    fn visit_str<E: de::Error>(self, s: &str) -> Result<Yaml, E> {
        Ok(Yaml::String(s.to_owned()))
    }

    fn visit_string<E: de::Error>(self, s: String) -> Result<Yaml, E> {
        Ok(Yaml::String(s))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Yaml, E> {
        Ok(Yaml::Null)
    }

    fn visit_none<E: de::Error>(self) -> Result<Yaml, E> {
        Ok(Yaml::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Yaml, D::Error> {
        FirstRead.deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Yaml, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(FirstRead)? {
            items.push(item);
        }
        Ok(Yaml::Sequence(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Yaml, A::Error> {
        let mut read = serde_yaml::Mapping::new();
        while let Some(key) = map.next_key_seed(FirstRead)? {
            match read.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(map.next_value_seed(FirstRead)?);
                }
                Entry::Occupied(entry) => {
                    return Err(de::Error::custom(duplicate_entry(entry.key())));
                }
            }
        }
        Ok(Yaml::Mapping(read))
    }

    // the parser gives a node with a tag as an enum: the tag is the variant
    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Yaml, A::Error> {
        let (tag, variant) = data.variant::<String>()?;
        if tag.is_empty() {
            return Err(de::Error::custom("empty YAML tag is not allowed"));
        }
        let value = variant.newtype_variant_seed(FirstRead)?;
        Ok(Yaml::Tagged(Box::new(TaggedValue {
            tag: Tag::new(tag),
            value,
        })))
    }
}

/// The error of a map with two keys that are the value `key`, in the words of the parser.
fn duplicate_entry(key: &Yaml) -> String {
    match key {
        Yaml::Null => "duplicate entry with null key".to_string(),
        Yaml::Bool(b) => format!("duplicate entry with key `{b}`"),
        Yaml::Number(n) => format!("duplicate entry with key {n}"),
        Yaml::String(s) => format!("duplicate entry with key {s:?}"),
        Yaml::Sequence(_) | Yaml::Mapping(_) | Yaml::Tagged(_) => {
            "duplicate entry in YAML map".to_string()
        }
    }
}

/// The second read of the documents of a YAML text. It gives the text of each float of a
/// document of the first read.
pub(super) struct SecondRead<'a> {
    documents: serde_yaml::Deserializer<'a>,
    /// The count of documents to pass over before the next document that needs a second read.
    skip: usize,
}

impl<'a> SecondRead<'a> {
    /// The second read of the documents of `text`.
    pub(super) fn new(text: &'a str) -> SecondRead<'a> {
        SecondRead {
            documents: serde_yaml::Deserializer::from_str(text),
            skip: 0,
        }
    }

    /// `doc` with each float that does not hold its number replaced by the text of the number.
    ///
    /// `doc` is the next document of the first read of the text. Give each document of the first
    /// read, in order: a document with no float needs no second read.
    ///
    /// # Errors
    ///
    /// The error of the parser, when the second read does not find the nodes of the first read.
    pub(super) fn exact(&mut self, doc: Yaml) -> Result<Yaml, serde_yaml::Error> {
        if !holds_float(&doc) {
            self.skip += 1;
            return Ok(doc);
        }
        let skip = std::mem::take(&mut self.skip);
        let again = self
            .documents
            .nth(skip)
            .ok_or_else(other_node::<serde_yaml::Error>)?;
        Reread(doc).deserialize(again)
    }
}

/// True when `node` holds a float at any depth, in a key or in a value.
fn holds_float(node: &Yaml) -> bool {
    match node {
        Yaml::Number(number) => number.is_f64(),
        Yaml::Sequence(items) => items.iter().any(holds_float),
        Yaml::Mapping(entries) => entries
            .iter()
            .any(|(key, value)| holds_float(key) || holds_float(value)),
        Yaml::Tagged(tagged) => holds_float(&tagged.value),
        Yaml::Null | Yaml::Bool(_) | Yaml::String(_) => false,
    }
}

/// The error when the second read of a text does not find the node of the first read.
fn other_node<E: de::Error>() -> E {
    E::custom("the second read of the YAML found another node than the first read")
}

/// A node of the first read. The second read of the same node gives the node with the text of each
/// float that does not hold its number.
struct Reread(Yaml);

impl<'de> DeserializeSeed<'de> for Reread {
    type Value = Yaml;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Yaml, D::Error> {
        match self.0 {
            // the parser gives the text of each scalar as a string
            Yaml::Number(number) if number.is_f64() => {
                let text = String::deserialize(deserializer)?;
                Ok(exact_number(number, text))
            }
            node @ (Yaml::Sequence(_) | Yaml::Mapping(_) | Yaml::Tagged(_)) => {
                deserializer.deserialize_any(Reread(node))
            }
            node => {
                IgnoredAny::deserialize(deserializer)?;
                Ok(node)
            }
        }
    }
}

impl<'de> Visitor<'de> for Reread {
    type Value = Yaml;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("the node of the first read")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Yaml, A::Error> {
        let Yaml::Sequence(items) = self.0 else {
            return Err(other_node());
        };
        items
            .into_iter()
            .map(|item| seq.next_element_seed(Reread(item))?.ok_or_else(other_node))
            .collect::<Result<_, _>>()
            .map(Yaml::Sequence)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Yaml, A::Error> {
        let Yaml::Mapping(entries) = self.0 else {
            return Err(other_node());
        };
        let mut read = serde_yaml::Mapping::with_capacity(entries.len());
        for (key, value) in entries {
            let key = map.next_key_seed(Reread(key))?.ok_or_else(other_node)?;
            let value = map.next_value_seed(Reread(value))?;
            // a float key that becomes its text can have the text of another key of the map
            match read.entry(key) {
                Entry::Vacant(entry) => {
                    entry.insert(value);
                }
                Entry::Occupied(entry) => {
                    let error = key_text(entry.key().clone())
                        .map_or_else(|error| error, |text| same_text_keys(&text));
                    return Err(de::Error::custom(error));
                }
            }
        }
        Ok(Yaml::Mapping(read))
    }

    // the parser gives a node with a tag as an enum: the tag is the variant
    fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<Yaml, A::Error> {
        let Yaml::Tagged(tagged) = self.0 else {
            return Err(other_node());
        };
        let TaggedValue { tag, value } = *tagged;
        let (IgnoredAny, variant) = data.variant()?;
        let value = variant.newtype_variant_seed(Reread(value))?;
        Ok(Yaml::Tagged(Box::new(TaggedValue { tag, value })))
    }
}

/// The float `number`, or `text` when the canonical text of `number` writes another number.
///
/// `text` is the text of the number in the YAML. A float that JSON cannot hold, such as `.inf`,
/// stays a float: the canonical form writes its text as the parser gives it.
fn exact_number(number: serde_yaml::Number, text: String) -> Yaml {
    let canonical = number.as_f64().and_then(serde_json::Number::from_f64);
    match canonical {
        Some(canonical) if !same_number(&text, &canonical.to_string()) => Yaml::String(text),
        _ => Yaml::Number(number),
    }
}

/// True when the texts `a` and `b` write one decimal number. A text that is not a decimal number
/// is no number.
fn same_number(a: &str, b: &str) -> bool {
    matches!((Decimal::parse(a), Decimal::parse(b)), (Some(a), Some(b)) if a == b)
}

/// The JSON document of `bytes`, with each float that does not hold its number replaced by the
/// text of the number.
///
/// The JSON parser reads a number that no 64-bit integer holds as an `f64`, as the YAML parser
/// does. So the rule of [`exact_number`] applies. When the canonical text of the float writes
/// another number than the text of the JSON, the document holds the text, as a string.
///
/// # Errors
///
/// The error of the JSON parser when `bytes` is not one JSON document.
pub(crate) fn exact_json(bytes: &[u8]) -> serde_json::Result<Value> {
    let mut document: Value = serde_json::from_slice(bytes)?;
    if json_holds_float(&document) {
        keep_number_texts(&mut document, serde_json::from_slice(bytes)?)?;
    }
    Ok(document)
}

/// True when the JSON `node` holds a float at any depth.
fn json_holds_float(node: &Value) -> bool {
    match node {
        Value::Number(number) => number.is_f64(),
        Value::Array(items) => items.iter().any(json_holds_float),
        Value::Object(entries) => entries.values().any(json_holds_float),
        Value::Null | Value::Bool(_) | Value::String(_) => false,
    }
}

/// Replace each float of `node` that does not hold its number by the text of the number. `text`
/// is the JSON text of `node`.
///
/// Strata reads each list and each object that holds a float again from its text, so that it
/// finds the text of each item.
fn keep_number_texts(node: &mut Value, text: &RawValue) -> serde_json::Result<()> {
    match node {
        Value::Number(number) => {
            if !same_number(text.get(), &number.to_string()) {
                *node = Value::String(text.get().to_string());
            }
        }
        Value::Array(items) => {
            let texts: Vec<&RawValue> = serde_json::from_str(text.get())?;
            for (item, text) in items.iter_mut().zip(texts) {
                if json_holds_float(item) {
                    keep_number_texts(item, text)?;
                }
            }
        }
        Value::Object(entries) => {
            // a key that the object holds twice has its last value, as in the first read
            let texts: BTreeMap<String, &RawValue> = serde_json::from_str(text.get())?;
            for (key, value) in entries.iter_mut() {
                if let Some(text) = texts.get(key).filter(|_| json_holds_float(value)) {
                    keep_number_texts(value, text)?;
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::String(_) => {}
    }
    Ok(())
}

/// A decimal number in one form for each value: two texts of one number give one form.
#[derive(Debug, PartialEq, Eq)]
struct Decimal {
    negative: bool,
    /// The significant digits, with no zero at the start or at the end. Zero has no digits.
    digits: String,
    /// The power of ten of the last digit.
    exponent: i128,
}

/// The largest exponent that [`Decimal::parse`] keeps. A text with a larger one gives a float of
/// zero or a float that is not finite. So its exponent never equals that of a canonical text.
const EXPONENT_LIMIT: i128 = i64::MAX as i128;

impl Decimal {
    /// The number of `text`, or `None` when `text` is not a decimal number.
    ///
    /// The form of the text is that of a float of Rust: a sign, digits with one point at most, and
    /// an exponent. The YAML parser and the canonical text of JSON write each finite float in it.
    fn parse(text: &str) -> Option<Decimal> {
        let (negative, unsigned) = signed(text);
        let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
            Some((mantissa, exponent)) => (mantissa, exponent_of(exponent)?),
            None => (unsigned, 0),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if whole.len() + fraction.len() == 0 || !all_digits(whole) || !all_digits(fraction) {
            return None;
        }
        let digits = format!("{whole}{fraction}");
        let significant = digits.trim_start_matches('0');
        let kept = significant.trim_end_matches('0');
        if kept.is_empty() {
            // zero has one form, whatever its sign and its exponent
            return Some(Decimal {
                negative: false,
                digits: String::new(),
                exponent: 0,
            });
        }
        let dropped = i128::try_from(significant.len() - kept.len()).ok()?;
        let point = i128::try_from(fraction.len()).ok()?;
        Some(Decimal {
            negative,
            digits: kept.to_string(),
            exponent: exponent - point + dropped,
        })
    }
}

/// The exponent of `text`, the part after `e`, up to [`EXPONENT_LIMIT`]. `None` when `text` is
/// not an exponent.
fn exponent_of(text: &str) -> Option<i128> {
    let (negative, digits) = signed(text);
    if digits.is_empty() || !all_digits(digits) {
        return None;
    }
    let size = digits.bytes().fold(0, |size: i128, digit| {
        (size * 10 + i128::from(digit - b'0')).min(EXPONENT_LIMIT)
    });
    Some(if negative { -size } else { size })
}

/// The sign of `text`, true for `-`, and the text after the sign.
fn signed(text: &str) -> (bool, &str) {
    match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    }
}

/// True when each character of `text` is an ASCII digit. Empty text is true.
fn all_digits(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit())
}

// The numbers that a float does not hold, in the file that the tests of strata use. The crate
// loads the file here alone, and the other unit tests read it as `content::number::numbers`.
#[cfg(test)]
#[path = "../../tests/common/numbers.rs"]
pub(crate) mod numbers;

#[cfg(test)]
mod tests;
