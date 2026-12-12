//! Symbolic paths without a layout invariant: the layout is read from
//! `Init` and grown by the assignments that leave it, and every answer is
//! exact for the original question.

use std::path::PathBuf;

use dive_api::symbolic::{
    self, CheckRequest, Json, Outcome, PathReceipt, Replay, Revision, Row, Status, Strategy,
};

type Checked = Result<(), Box<dyn std::error::Error>>;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> std::io::Result<Self> {
        let path =
            std::env::temp_dir().join(format!("dive-path-layout-{name}-{}", std::process::id()));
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

const COUNTER: &str = r"---- MODULE Model ----
EXTENDS Naturals
CONSTANT N
VARIABLE x
Init == x = 0
Next == x' = (x + 1) % N
Safe == x # 3
====
";

#[test]
fn a_layout_grown_from_init_values_answers_the_bound() -> Checked {
    let folder = Folder::new("values")?;
    // Core reaches x = 3 after three steps with N = 5.
    let cfg = "CONSTANT N = 5\nINIT Init\nNEXT Next\nINVARIANT Safe\n";
    let (status, row) = folder.check(COUNTER, cfg, 5)?;
    assert_eq!(status, Status::Violation, "{row:?}");
    assert_eq!(depth(&row), Some(3));
    assert_eq!(row.get("trace_validated"), Some(&Json::Bool(true)));
    folder.replay()?;
    // The binding records that no layout invariant was used.
    let query = row.get("query").ok_or("no query")?;
    assert_eq!(query.get("type_invariant"), Some(&Json::Null));
    // With N = 3 the counter never reaches 3.
    let (status, row) = folder.check(COUNTER, &cfg.replace("N = 5", "N = 3"), 5)?;
    assert_eq!(status, Status::Success, "{row:?}");
    assert_eq!(text(&row, "verdict"), "bounded-safe");
    Ok(())
}

#[test]
fn a_layout_that_keeps_growing_is_refused_by_name() -> Checked {
    let folder = Folder::new("growing")?;
    let module = COUNTER.replace("(x + 1) % N", "x + 1");
    let cfg = "CONSTANT N = 5\nINIT Init\nNEXT Next\nINVARIANT Big\n";
    let module = module.replace("Safe == x # 3", "Big == x < 100");
    // Five steps need the values 0..5: six trials.
    let (status, row) = folder.check(&module, cfg, 5)?;
    assert_eq!(status, Status::Success, "{row:?}");
    assert_eq!(text(&row, "verdict"), "bounded-safe");
    // Twenty steps would need more trials than inference makes: a named
    // refusal, never a clean bound.
    let (status, row) = folder.check(&module, cfg, 20)?;
    assert_eq!(status, Status::Unsupported, "{row:?}");
    assert_eq!(
        text(&row, "reason"),
        "cannot certify inferred finite layout: enabled assignment leaves bounds for x"
    );
    Ok(())
}

/// A two-house riddle in the shape of the Einstein puzzle: `Init` is a
/// conjunction of memberships, nothing moves, and the claim is the negated
/// answer.
const RIDDLE: &str = r#"---- MODULE Model ----
EXTENDS Naturals
VARIABLES color1, color2, pet1, pet2
vars == <<color1, color2, pet1, pet2>>
Init ==
    /\ color1 \in {"red", "blue"}
    /\ color2 \in {"red", "blue"}
    /\ pet1 \in {"cat", "dog"}
    /\ pet2 \in {"cat", "dog"}
Next == UNCHANGED vars
Spec == Init /\ [][Next]_vars
Solution == /\ color1 = "red" /\ color2 = "blue"
            /\ pet2 = "cat" /\ pet1 # pet2
FindSolution == ~Solution
====
"#;

#[test]
fn an_init_of_memberships_is_its_own_layout() -> Checked {
    let folder = Folder::new("riddle")?;
    let cfg = "INVARIANT FindSolution\nSPECIFICATION Spec\n";
    let (status, row) = folder.check(RIDDLE, cfg, 5)?;
    assert_eq!(status, Status::Violation, "{row:?}");
    assert_eq!(depth(&row), Some(0), "a one-state word");
    folder.replay()?;
    // A clue no initial state meets: the claim holds on every state.
    let changed = RIDDLE.replace(r#"pet2 = "cat""#, r#"pet2 = "fish""#);
    let (status, row) = folder.check(&changed, cfg, 5)?;
    assert_eq!(status, Status::Success, "{row:?}");
    assert_eq!(text(&row, "verdict"), "bounded-safe");
    Ok(())
}
