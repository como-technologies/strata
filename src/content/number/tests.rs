use serde_json::{Value, json};

use super::*;
use crate::content::canon::{Canon, canon_yaml, canonical_json, hash_yaml, same_text_keys};

/// The canonical form of the YAML `text`, which must parse.
fn canon(text: &str) -> Value {
    match canon_yaml(text) {
        Canon::Parsed(value) => value,
        Canon::Unparseable(e) => panic!("{text:?} does not parse: {e}"),
    }
}

/// The hash of the YAML `text`, which must parse.
fn hash(text: &str) -> String {
    let (hash, error) = hash_yaml(text);
    assert_eq!(error, None, "{text:?}");
    hash
}

/// 2^128 and 2^128 + 1: the parser reads an integer that 128 bits do not hold as a float, and the
/// two have one float.
const ABOVE_128_BITS: [&str; 2] = [
    "340282366920938463463374607431768211456",
    "340282366920938463463374607431768211457",
];

#[test]
fn two_integers_above_128_bits_that_differ_in_the_last_digit_give_two_hashes() {
    let [a, b] = ABOVE_128_BITS.map(|n| hash(&format!("bigNumber: {n}\n")));
    assert_ne!(a, b);
}

#[test]
fn two_floats_that_differ_after_the_17th_significant_digit_give_two_hashes() {
    for (a, b) in [
        ("0.10000000000000000001", "0.10000000000000000002"),
        ("1.2345678901234567891e5", "1.2345678901234567892e5"),
        ("1e-400", "2e-400"),
        ("9007199254740993.0", "9007199254740992.0"),
    ] {
        assert_ne!(
            hash(&format!("x: {a}\n")),
            hash(&format!("x: {b}\n")),
            "{a} {b}"
        );
    }
}

#[test]
fn a_number_that_its_float_does_not_hold_is_its_text() {
    for text in [
        ABOVE_128_BITS[1],
        "-0.10000000000000000001",
        "+1.00000000000000000001",
        "1e-400",
        "!!float 1.00000000000000000001",
    ] {
        let kept = text.trim_start_matches("!!float ");
        assert_eq!(canon(&format!("x: {text}\n")), json!({"x": kept}), "{text}");
    }
}

#[test]
fn a_number_that_its_float_holds_keeps_its_canonical_text() {
    for (text, written) in [
        ("1.5", "1.5"),
        ("0.1", "0.1"),
        ("1.50", "1.5"),
        ("+1.5", "1.5"),
        (".5", "0.5"),
        ("1.", "1.0"),
        ("1e3", "1000.0"),
        ("1E3", "1000.0"),
        ("-2.5e-3", "-0.0025"),
        ("0.30000000000000004", "0.30000000000000004"),
        ("6.02214076e23", "6.02214076e+23"),
        ("1.7976931348623157e308", "1.7976931348623157e+308"),
        ("5e-324", "5e-324"),
        ("0.0", "0.0"),
        ("-0.0", "-0.0"),
        ("0e-99999999999999999999999", "0.0"),
        ("100000000000000000000000000000000000000000", "1e+41"),
        ("!!float 2", "2.0"),
    ] {
        let value = canon(&format!("x: {text}\n"));
        assert!(value["x"].is_number(), "{text}: {value}");
        assert_eq!(
            canonical_json(&value),
            format!(r#"{{"x":{written}}}"#),
            "{text}"
        );
    }
}

#[test]
fn a_float_that_json_cannot_hold_keeps_the_text_of_the_parser() {
    assert_eq!(
        canon("a: .inf\nb: -.Inf\nc: .NaN\n"),
        json!({"a": ".inf", "b": "-.inf", "c": ".nan"})
    );
}

#[test]
fn an_integer_that_64_bits_hold_is_a_number() {
    assert_eq!(
        canon("a: 18446744073709551615\nb: -9223372036854775808\n"),
        json!({"a": u64::MAX, "b": i64::MIN})
    );
}

#[test]
fn a_number_in_a_key_a_list_a_tag_an_alias_and_a_later_document_keeps_its_text() {
    let big = ABOVE_128_BITS[1];
    let text = format!(
        "a: 1\n---\n{big}: k\nlist: [1.5, &n {big}]\nagain: *n\ntagged: !custom {big}\n\
         deep: !custom {{n: [{big}]}}\n"
    );
    assert_eq!(
        canon(&text),
        json!([
            {"a": 1},
            {
                big: "k",
                "list": [1.5, big],
                "again": big,
                "tagged": big,
                "deep": {"n": [big]},
            }
        ])
    );
}

#[test]
fn the_canonical_text_of_a_number_that_its_float_does_not_hold_reads_again_as_its_own_canonical_form()
 {
    let text = format!("x: {}\ny: 0.10000000000000000001\n", ABOVE_128_BITS[1]);
    let written = canonical_json(&canon(&text));
    assert_eq!(hash(&written), hash(&text));
}

#[test]
fn a_decimal_has_one_form_for_each_value() {
    let one = |text: &str| Decimal::parse(text).unwrap_or_else(|| panic!("{text}"));
    assert_eq!(one("1.50"), one("15e-1"));
    assert_eq!(one("0001.5000"), one("+1.5"));
    assert_eq!(one("1e3"), one("1000.0"));
    assert_eq!(one("-0.0"), one("0e5"));
    assert_ne!(one("1.5"), one("-1.5"));
    assert_ne!(one("1e-99999999999999999999999"), one("0.0"));
    assert_eq!(
        one("12.5e-2"),
        Decimal {
            negative: false,
            digits: "125".to_string(),
            exponent: -3,
        }
    );
}

#[test]
fn a_text_that_is_not_a_decimal_number_has_no_decimal() {
    for text in [
        "", ".", "-", "e5", "1e", "1e+", "1.2.3", "1x", "+-1", "-+1", ".inf", "0x10", "1_000",
    ] {
        assert_eq!(Decimal::parse(text), None, "{text:?}");
    }
}

#[test]
fn a_number_key_that_is_its_text_and_a_string_key_with_that_text_do_not_parse() {
    let big = ABOVE_128_BITS[1];
    for text in [
        format!("{big}: a\n\"{big}\": b\n"),
        format!("\"{big}\": b\n{big}: a\n"),
        format!("m: {{!custom {big}: a, !custom \"{big}\": b}}\n"),
    ] {
        match canon_yaml(&text) {
            Canon::Unparseable(e) => assert!(e.contains(&same_text_keys(big)), "{e}"),
            Canon::Parsed(v) => panic!("{text:?} parsed as {v}"),
        }
    }
}
