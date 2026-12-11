//! Symbolic paths whose `Init` is a product of memberships: the initial
//! states are one predicate over the layout, so an `Init` far beyond the
//! 100000 expanded witnesses is answered exactly (#1643).

use std::path::PathBuf;

use dive_api::symbolic::{
    self, CheckRequest, Json, Outcome, PathReceipt, Replay, Revision, Row, Status, Strategy,
};

type Checked = Result<(), Box<dyn std::error::Error>>;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> std::io::Result<Self> {
        let path =
            std::env::temp_dir().join(format!("dive-path-init-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Writes `Model.tla` and `Model.cfg` and checks `bound` with no
    /// `--type-invariant`.
    fn check(
        &self,
        module: &str,
        cfg: &str,
        bound: u32,
    ) -> Result<(Status, Row), Box<dyn std::error::Error>> {
        std::fs::write(self.file("Model.tla"), module)?;
        std::fs::write(self.file("Model.cfg"), cfg)?;
        let _ = std::fs::remove_file(self.file("word.json"));
        let mut request = CheckRequest::new(
            self.file("Model.tla"),
            self.file("Model.cfg"),
            Strategy::symbolic_path(vec![bound], None, PathReceipt::default()),
        );
        request.trace = Some(self.file("word.json"));
        let mut rows = Vec::new();
        let outcome = symbolic::check(&request, &mut |row| rows.push(row.clone()))?;
        let Outcome::Done(status) = outcome else {
            return Err(format!("no row: {outcome:?}").into());
        };
        let row = rows.pop().ok_or("no row")?;
        Ok((status, row))
    }

    /// Replays the written word against the model, independently of the
    /// check.
    fn replay(&self) -> Checked {
        let text = std::fs::read_to_string(self.file("word.json"))?;
        let word = json(&serde_json::from_str(&text)?);
        let revision = Revision::new(self.file("Model.tla"), self.file("Model.cfg"));
        symbolic::validate_trace(&revision, &word, Replay::Tlc)?;
        Ok(())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `value` as the engine's JSON.
fn json(value: &serde_json::Value) -> Json {
    match value {
        serde_json::Value::Null => Json::Null,
        serde_json::Value::Bool(flag) => Json::Bool(*flag),
        serde_json::Value::Number(number) => number
            .as_i64()
            .map_or_else(|| Json::Float(number.as_f64().unwrap_or(0.0)), Json::from),
        serde_json::Value::String(text) => Json::Str(text.clone()),
        serde_json::Value::Array(items) => Json::Array(items.iter().map(json).collect()),
        serde_json::Value::Object(members) => Json::object(
            members
                .iter()
                .map(|(key, value)| (key.clone(), json(value))),
        ),
    }
}

fn text(row: &Row, key: &str) -> String {
    row.get(key)
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn depth(row: &Row) -> Option<i64> {
    row.get("path_depth")
        .and_then(Json::as_int)
        .and_then(|d| i64::try_from(d).ok())
}

/// Six free digits and one fixed: a million initial states, ten times the
/// expansion's limit.
const WIDE: &str = r"---- MODULE Model ----
EXTENDS Naturals
VARIABLES a, b, c, d, e, f, g
vars == <<a, b, c, d, e, f, g>>
Digit == 0..9
Init == /\ a \in Digit /\ b \in Digit /\ c \in Digit /\ d \in Digit
        /\ e \in Digit /\ f \in Digit /\ g \in {7}
Next == UNCHANGED vars
Spec == Init /\ [][Next]_vars
Sum == a + b + c + d + e + f
Small == Sum < LIMIT
====
";

#[test]
fn a_product_init_beyond_the_expansion_limit_is_answered() -> Checked {
    let folder = Folder::new("wide")?;
    // Only all nines reach 54.
    let module = WIDE.replace("LIMIT", "54");
    let cfg = "INVARIANT Small\nSPECIFICATION Spec\n";
    let (status, row) = folder.check(&module, cfg, 2)?;
    assert_eq!(status, Status::Violation, "{row:?}");
    assert_eq!(depth(&row), Some(0), "a one-state word");
    assert_eq!(row.get("trace_validated"), Some(&Json::Bool(true)));
    folder.replay()?;
    // No digit sum reaches 55: all million states are admitted.
    let module = WIDE.replace("LIMIT", "55");
    let (status, row) = folder.check(&module, cfg, 2)?;
    assert_eq!(status, Status::Success, "{row:?}");
    assert_eq!(text(&row, "verdict"), "bounded-safe");
    let Some(Json::Array(bounds)) = row.get("completed_bounds") else {
        return Err(format!("no bounds: {row:?}").into());
    };
    let admitted: Vec<String> = bounds
        .iter()
        .map(|bound| format!("{:?}", bound.get("admitted_states")))
        .collect();
    let million = format!("{:?}", Some(&Json::from(1_000_000_u64)));
    assert_eq!(admitted, vec![million], "{row:?}");
    Ok(())
}

#[test]
fn an_init_outside_the_product_shape_is_still_expanded() -> Checked {
    let folder = Folder::new("disjunct")?;
    // A disjunction is not a product: the expansion answers as before.
    let module = WIDE
        .replace("LIMIT", "54")
        .replace("/\\ g \\in {7}", "/\\ (g = 7 \\/ g = 8)");
    let cfg = "INVARIANT Small\nSPECIFICATION Spec\n";
    let (status, row) = folder.check(&module, cfg, 2)?;
    assert_eq!(status, Status::Unsupported, "{row:?}");
    assert_eq!(
        text(&row, "reason"),
        "Init exceeds 100000 expanded witnesses"
    );
    Ok(())
}
