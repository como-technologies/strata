use super::*;
use serde_json::json;

#[test]
fn the_text_of_a_change_flag_is_its_name_in_the_documents() {
    for flag in [
        ChangeFlag::Identity,
        ChangeFlag::Upstream,
        ChangeFlag::Authored,
        ChangeFlag::Images,
        ChangeFlag::Charts,
    ] {
        assert_eq!(
            serde_json::to_value(flag).unwrap(),
            Value::from(flag.as_str()),
            "{flag:?}"
        );
    }
}

/// A pack of the layer `csi` from a ref with the fields of `fields` over a base ref.
fn csi(fields: &[(&str, &str)]) -> Pack {
    let mut doc = json!({
        "name": "csi-aws-ebs", "layer": "csi", "type": "spectro", "tag": "1.65.0",
        "version": "1.65.0", "packUid": "uid-1", "registryUid": "reg-1",
        "digest": "sha256:aaa", "values": "a: 1\n",
    });
    for (k, v) in fields {
        doc[*k] = Value::from(*v);
    }
    Pack::from_api(&doc, &[])
}

#[test]
fn each_change_flag_lights_for_the_fields_that_its_meaning_names() {
    let new_build = [("packUid", "uid-2"), ("digest", "sha256:bbb")];
    let with = |extra: &[(&'static str, &'static str)]| {
        let mut f = new_build.to_vec();
        f.extend_from_slice(extra);
        f
    };
    /// One pair of sides: the fields of side B over the base, and what the diff gives.
    struct Case {
        name: &'static str,
        b: Vec<(&'static str, &'static str)>,
        flags: Vec<ChangeFlag>,
        digest_moved: bool,
        tag_renamed: bool,
    }
    let cases = [
        Case {
            name: "a new version",
            b: with(&[("tag", "1.66.0"), ("version", "1.66.0")]),
            flags: vec![ChangeFlag::Identity],
            digest_moved: true,
            tag_renamed: false,
        },
        Case {
            name: "a push again of the version",
            b: vec![("digest", "sha256:bbb")],
            flags: vec![ChangeFlag::Upstream],
            digest_moved: true,
            tag_renamed: false,
        },
        Case {
            name: "another registry at one version",
            b: with(&[("registryUid", "reg-2")]),
            flags: vec![ChangeFlag::Identity, ChangeFlag::Upstream],
            digest_moved: true,
            tag_renamed: false,
        },
        Case {
            name: "a renamed tag of the same build",
            b: vec![("tag", "1.65.x")],
            flags: vec![ChangeFlag::Identity],
            digest_moved: false,
            tag_renamed: true,
        },
        Case {
            name: "new values",
            b: vec![("values", "a: 2\n")],
            flags: vec![ChangeFlag::Authored],
            digest_moved: false,
            tag_renamed: false,
        },
    ];
    for c in cases {
        let pd = compared_pack_diff("csi/csi-aws-ebs", &csi(&[]), &csi(&c.b));
        assert_eq!(pd.flags(), c.flags, "{}", c.name);
        assert_eq!(pd.digest_moved(), c.digest_moved, "{}", c.name);
        assert_eq!(pd.tag_renamed, c.tag_renamed, "{}", c.name);
    }

    // a floating tag that moved names another build: a new version, and no UPSTREAM
    let tag = [("tag", "1.65.x")];
    let floating = compared_pack_diff(
        "csi/csi-aws-ebs",
        &csi(&tag),
        &csi(&with(&[("tag", "1.65.x"), ("version", "1.65.1")])),
    );
    assert_eq!(floating.flags(), [ChangeFlag::Identity]);
    assert!(floating.digest_moved() && !floating.tag_renamed);

    // a manifest pack whose uid Palette mints for each profile: IDENTITY, and the same content
    let manifest = |uid: &'static str| {
        csi(&[
            ("type", "manifest"),
            ("registryUid", ""),
            ("packUid", uid),
            ("digest", ""),
        ])
    };
    let minted = compared_pack_diff("csi/csi-aws-ebs", &manifest("m-1"), &manifest("m-2"));
    assert_eq!(minted.flags(), [ChangeFlag::Identity]);
    assert!(minted.minted_uid_only && !minted.digest_moved());
}
