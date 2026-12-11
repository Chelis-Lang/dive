//! `Json!ToJson` on Core, at state time, in both profiles.
#![allow(clippy::unwrap_used, reason = "test assertions and temporary fixtures")]

#[path = "support/refused.rs"]
mod refused;

use dive_api::{CheckRequest, check_file};
use serde_json::Value;

fn check(name: &str, inv: &str, compat_tlc: bool) -> (Value, u8) {
    let root = std::env::temp_dir().join(format!(
        "dive-core-json-{}-{name}-{compat_tlc}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join(format!("{name}.tla"));
    std::fs::write(
        &file,
        format!(
            "---- MODULE {name} ----\nEXTENDS Naturals, Sequences, Json\nVARIABLE x\n\
             Init == x = 1\nNext == x' = 3 - x\nInv == {inv}\n====\n"
        ),
    )
    .unwrap();
    std::fs::write(
        root.join(format!("{name}.cfg")),
        "INIT Init\nNEXT Next\nINVARIANT Inv\n",
    )
    .unwrap();
    let report = check_file(&CheckRequest {
        config: Some(root.join(format!("{name}.cfg"))),
        file,
        workers: Some(1),
        compat_tlc,
        ..CheckRequest::default()
    })
    .unwrap();
    let out = (report.to_json(), report.exit_code());
    std::fs::remove_dir_all(&root).unwrap();
    out
}

#[test]
fn state_time_to_json_matches_tlc_in_both_profiles() {
    // TLC's text for each (`dive-eval`'s `json` tests and fixture).
    let inv = r#"x = 2 \/ (
        /\ ToJson(x) = "1"
        /\ ToJson(x = 1) = "true"
        /\ ToJson(<<>>) = "[]"
        /\ ToJson({x + 2, x, x + 1}) = "[1,2,3]"
        /\ ToJson(x..3) = "[1,2,3]"
        /\ ToJson([i \in 1..2 |-> i * x]) = "[1,2]"
        /\ ToJson([a |-> x]) = "{\"a\":1}"
        /\ ToJson(<<"x", TRUE, <<x, 2>>>>) = "[\"x\",true,[1,2]]")"#;
    for compat_tlc in [false, true] {
        let (json, _) = check("JsonCommon", inv, compat_tlc);
        assert_eq!(json["verdict"], "success", "{compat_tlc}: {json}");
        assert_eq!(json["statistics"]["distinct"], 2, "{json}");
    }
}

#[test]
fn objects_of_several_keys_have_canonical_order_and_refuse_under_compat() {
    let inv = r#"x = 2 \/ ToJson([b |-> x, a |-> 2]) = "{\"a\":2,\"b\":1}""#;
    let (json, _) = check("JsonKeys", inv, false);
    assert_eq!(json["verdict"], "success", "{json}");
    let (json, exit) = check("JsonKeys", inv, true);
    refused::assert_refused(&json, exit, "history-dependent object order");
}
