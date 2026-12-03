//! The definitions in jq that the programs of the rules share.
//!
//! A rule names a definition of [`SHARED`], and writes no copy of it in its program. The engine
//! loads each definition beside the standard library of jq. A `jq` line of the report puts each
//! definition that its program names in front, so that the line runs in the `jq` tool too.

use jaq_core::load;

/// A definition of jq, as the engine loads it.
type Def = load::parse::Def<&'static str>;

/// Each shared definition: its name, and its text in jq. A definition can name one that comes
/// before it in the table, and no other.
///
/// - `or_cluster($value)` gives the input, or `$value` when the input is empty or `null`. The create
///   gives an empty field of the placement of a pool the field of the placement of the cluster.
/// - `layer_annotations($layer)` gives the annotations of the first pack of the layer `$layer`
///   in the profiles of the world, from `packFacts`, or an empty object.
/// - `is_ipv4` is true for an IPv4 address as Palette parses it: four numbers of 0 to 255, with
///   no zero at the start of a number.
/// - `is_ipv6` is true for an IPv6 address as Palette parses it. A `::` stands for one or more
///   groups of zeros, and the last 32 bits can be an IPv4 address. A zone, such as `%eth0`, is no
///   part of an address.
/// - `is_dns_name` is true for a DNS name as Palette reads one: labels of letters, digits, `_`,
///   and `-`, of 63 characters or fewer, with no `-` at the start. A `.` or a `_` can end the
///   name, and an IPv4 address is no DNS name.
pub(super) const SHARED: [(&str, &str); 5] = [
    (
        "or_cluster",
        r#"def or_cluster($value): if (. // "") == "" then ($value // "") else . end; "#,
    ),
    (
        "layer_annotations",
        r#"def layer_annotations($layer): ([ (.profiles // [])[] | .packs[] | select(.layer == $layer) | .packUid ] | .[0]) as $u | (.packFacts[$u // ""].annotations // {}); "#,
    ),
    (
        "is_ipv4",
        r#"def is_ipv4: test("^((25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])\\.){3}(25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])$"); "#,
    ),
    (
        "is_ipv6",
        r#"def is_ipv6: . as $s | (if ($s | test("\\.")) then ($s | split(":") | last) else null end) as $v4 | (if $v4 == null then $s else ($s | .[0:(length - ($v4 | length))]) + "0:0" end) as $hex | ($hex | split("::")) as $parts | ([ $parts[] | if . == "" then [] else split(":") end ]) as $groups | ($s | contains(":")) and ($v4 == null or ($v4 | is_ipv4)) and ($hex | test("^[0-9A-Fa-f:]+$")) and ($parts | length) <= 2 and all($groups[][]; test("^[0-9A-Fa-f]{1,4}$")) and (if ($parts | length) == 2 then ($groups | map(length) | add) <= 7 else ($groups[0] | length) == 8 end); "#,
    ),
    (
        "is_dns_name",
        r#"def is_dns_name: (gsub("\\."; "") | length) <= 255 and test("^([a-zA-Z0-9_]{1}[a-zA-Z0-9_-]{0,62}){1}(\\.[a-zA-Z0-9_]{1}[a-zA-Z0-9_-]{0,62})*[\\._]?$") and (is_ipv4 | not); "#,
    ),
];

/// The definitions of [`SHARED`], parsed, for the library of the engine.
#[expect(
    clippy::expect_used,
    reason = "each definition is a constant, and a test of this module parses each one"
)]
pub(super) fn defs() -> impl Iterator<Item = Def> {
    SHARED.into_iter().flat_map(|(_, text)| {
        load::parse(text, |p| p.defs()).expect("each shared definition parses")
    })
}

/// The text of each definition of [`SHARED`] that `program` names, and of each definition that
/// one of those names, in the order of the table.
pub(super) fn named_by(program: &str) -> Vec<&'static str> {
    // a definition names only the ones before it, so one walk from the end finds each of them
    let mut names = program.to_string();
    let mut picked = Vec::new();
    for (name, text) in SHARED.iter().rev() {
        if names.contains(name) {
            names.push_str(text);
            picked.push(*text);
        }
    }
    picked.reverse();
    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jq::Jq;
    use serde_json::json;

    #[test]
    fn each_shared_definition_parses_to_one_definition() {
        assert_eq!(defs().count(), SHARED.len());
        for (name, text) in SHARED {
            assert!(text.starts_with(&format!("def {name}")), "{name}");
        }
    }

    /// A definition names only the ones before it in the table, so a line of the `jq` tool can
    /// put the definitions in the order of the table.
    #[test]
    fn a_program_gets_each_definition_that_it_names_and_each_one_that_those_name_in_order() {
        let text = |name: &str| SHARED.iter().find(|(n, _)| *n == name).unwrap().1;
        assert_eq!(
            named_by(".host | is_dns_name"),
            [text("is_ipv4"), text("is_dns_name")]
        );
        assert_eq!(
            named_by("is_ipv6 or is_ipv4"),
            [text("is_ipv4"), text("is_ipv6")]
        );
        assert_eq!(
            named_by(r#"layer_annotations("os")"#),
            [text("layer_annotations")]
        );
        assert!(named_by(".entity.spec").is_empty());
        for (at, (name, text)) in SHARED.iter().enumerate() {
            let later = SHARED[at + 1..].iter().find(|(n, _)| text.contains(n));
            assert_eq!(later, None, "{name} names a definition after it");
        }
    }

    #[test]
    fn the_address_definitions_read_an_address_as_palette_reads_it() {
        let jq = Jq::new();
        let is = |definition: &str, text: &str| {
            jq.first("t", definition, &json!(text), None).unwrap() == json!(true)
        };
        for text in ["10.10.154.252", "0.0.0.0", "255.255.255.255"] {
            assert!(is("is_ipv4", text), "{text}");
        }
        for text in ["256.1.1.1", "010.1.1.1", "1.1.1", "1.1.1.1.1", "1.1.1.1/24", "", "::1"] {
            assert!(!is("is_ipv4", text), "{text}");
        }
        for text in ["::", "::1", "fd00::154", "1:2:3:4:5:6:7:8", "::ffff:10.1.1.1", "FE80::1"] {
            assert!(is("is_ipv6", text), "{text}");
        }
        for text in ["fd00::zz", "1::2::3", "1:2:3:4:5:6:7:8:9", "fe80::1%eth0", ":1", "1:", "1.2.3.4"] {
            assert!(!is("is_ipv6", text), "{text}");
        }
        for text in ["lab", "lab.example.com", "lab.example.com.", "_srv.lab", "a-.b", "999.1.1.1"] {
            assert!(is("is_dns_name", text), "{text}");
        }
        for text in ["", "-lab", "10.1.1.1", "lab..example", "lab example", "fd00::1", &"a".repeat(64)] {
            assert!(!is("is_dns_name", text), "{text}");
        }
    }

    #[test]
    fn layer_annotations_gives_the_annotations_of_the_first_pack_of_the_layer() {
        let world = json!({
            "profiles": [{"packs": [
                {"layer": "os", "packUid": "os-1"},
                {"layer": "os", "packUid": "os-2"},
                {"layer": "k8s", "packUid": "k8s-1"},
            ]}],
            "packFacts": {
                "os-1": {"annotations": {"os_version": "u-2204"}},
                "os-2": {"annotations": {"os_version": "u-2404"}},
            },
        });
        let jq = Jq::new();
        let annotations = |layer: &str| {
            jq.first("t", &format!("layer_annotations(\"{layer}\")"), &world, None)
                .unwrap()
        };
        assert_eq!(annotations("os"), json!({"os_version": "u-2204"}));
        assert_eq!(annotations("k8s"), json!({}));
        assert_eq!(annotations("csi"), json!({}));
    }
}
