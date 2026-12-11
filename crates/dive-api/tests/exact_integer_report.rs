//! The state values of `dive check --output json` and of the simulate report
//! hold integers exactly: a number up to 2^53 in magnitude,
//! `{"int": "<digits>"}` beyond.

use serde_json::json;

type Checked = Result<(), Box<dyn std::error::Error>>;

struct Directory(std::path::PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn counterexample_values_past_2_53_are_tagged_and_exact() -> Checked {
    let folder =
        Directory(std::env::temp_dir().join(format!("dive-exact-report-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&folder.0);
    std::fs::create_dir_all(&folder.0)?;
    let module = folder.0.join("Wide.tla");
    let config = folder.0.join("Wide.cfg");
    std::fs::write(
        &module,
        "---- MODULE Wide ----\nEXTENDS Integers\nVARIABLE x\n\
         Init == x = 7\n\
         Next == x' = IF x = 7 THEN 2^63 ELSE 2^64 + 1\n\
         Inv == x # 2^64 + 1\n====\n",
    )?;
    std::fs::write(&config, "INIT Init\nNEXT Next\nINVARIANT Inv\n")?;
    let request = dive_api::CheckRequest {
        file: module,
        config: Some(config),
        workers: Some(1),
        ..dive_api::CheckRequest::default()
    };
    let report = dive_api::check_file(&request)?.to_json();
    assert_eq!(report["verdict"], "invariant-violation", "{report}");
    let states = report["counterexample"]["states"]
        .as_array()
        .ok_or("no counterexample states")?;
    let values: Vec<&serde_json::Value> =
        states.iter().map(|state| &state["values"]["x"]).collect();
    assert_eq!(
        values,
        [
            &json!(7),
            &json!({"int": "9223372036854775808"}),
            &json!({"int": "18446744073709551617"}),
        ],
        "{report}"
    );
    // The transported trace document uses the same form.
    let trace = &report["counterexample"]["trace"]["states"];
    assert_eq!(
        trace[1]["values"]["x"],
        json!({"int": "9223372036854775808"})
    );
    assert_eq!(
        trace[2]["values"]["x"],
        json!({"int": "18446744073709551617"})
    );
    Ok(())
}

#[test]
fn simulate_report_trees_hold_values_past_2_64_exactly() -> Checked {
    let folder = Directory(
        std::env::temp_dir().join(format!("dive-exact-simulate-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(&folder.0);
    std::fs::create_dir_all(&folder.0)?;
    let module = folder.0.join("Wide.tla");
    std::fs::write(
        &module,
        "---- MODULE Wide ----\nEXTENDS Integers\nVARIABLE x\n\
         Init == x = 7\n\
         Next == x' = IF x = 7 THEN 2^63 ELSE 2^64 + 1\n====\n",
    )?;
    std::fs::write(folder.0.join("Wide.cfg"), "INIT Init\nNEXT Next\n")?;
    let mut request = dive_api::SimulateRequest::default();
    request.file = module;
    request.compat_tlc = false;
    request.seed = Some(1);
    request.depth = Some(3);
    request.traces = 1;
    let report = dive_api::simulate_file(&request)?;
    let tree = report.to_json();
    let trace = &tree["traces"][0];
    assert_eq!(trace["validation"]["result"], "valid", "{tree}");
    let wide = [
        json!(7),
        json!({"int": "9223372036854775808"}),
        json!({"int": "18446744073709551617"}),
    ];
    for (index, expected) in wide.iter().enumerate() {
        assert_eq!(&trace["tlc_states"][index]["x"], expected, "{tree}");
        assert_eq!(
            &trace["document"]["states"][index]["values"]["x"],
            expected,
            "{tree}"
        );
    }
    // The tree and the streamed text are the same document.
    let mut text = Vec::new();
    report.write_json(&mut text, None)?;
    assert_eq!(String::from_utf8(text)?, tree.to_string());
    Ok(())
}
