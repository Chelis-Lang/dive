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

/// `MkSeq` and `FunAsSeq` as the Apalache 0.63.0 standard module defines
/// them (Apache License 2.0), the operators Einstein's `Permutation` uses.
const APALACHE: &str = r"---- MODULE Apalache ----
LOCAL INSTANCE Integers
MkSeq(__N, __F(_)) ==
    [ __i \in (1..__N) |-> __F(__i) ]
LOCAL INSTANCE Sequences
FunAsSeq(__fn, __len, __capacity) ==
    LET __FunAsSeq_elem_ctor(__i) == __fn[__i] IN
    SubSeq(MkSeq(__capacity, __FunAsSeq_elem_ctor), 1, __len)
====
";

/// The Examples `EinsteinRiddle/Einstein.tla`, comments removed and the
/// module renamed. Its `Init` has 199,065,600 states.
const EINSTEIN: &str = r##"---- MODULE Model ----
EXTENDS Naturals, FiniteSets, Apalache
House == 1..5
Permutation(S) == {
  FunAsSeq(p, 5, 5) : p \in {
    p \in [ House -> S ] :
      /\ p[2] \in S \ {p[1]}
      /\ p[3] \in S \ {p[1], p[2]}
      /\ p[4] \in S \ {p[1], p[2], p[3]}
      /\ p[5] \in S \ {p[1], p[2], p[3], p[4]}
    }
  }
NATIONALITIES == Permutation({ "brit", "swede", "dane", "norwegian", "german" })
DRINKS == Permutation({ "beer", "coffee", "mylk", "tea", "water" })
COLORS == Permutation({ "red", "white", "blue", "green", "yellow" })
PETS == Permutation({ "bird", "cat", "dog", "fish", "horse" })
CIGARS == Permutation({ "blend", "bm", "dh", "pm", "prince" })
VARIABLES
    nationality,    \* tuple of nationalities
    colors,         \* tuple of house colors
    pets,           \* tuple of pets
    cigars,         \* tuple of cigars
    drinks          \* tuple of drinks
------------------------------------------------------------
BritLivesInTheRedHouse == \E i \in 2..5 : nationality[i] = "brit" /\ colors[i] = "red"
SwedeKeepsDogs == \E i \in 2..5 : nationality[i] = "swede" /\ pets[i] = "dog"
DaneDrinksTea == \E i \in 2..5 : nationality[i] = "dane" /\ drinks[i] = "tea"
GreenLeftOfWhite == \E i \in 1..4 : colors[i] = "green" /\ colors[i + 1] = "white"
GreenOwnerDrinksCoffee == \E i \in 1..5 \ {3} : colors[i] = "green" /\ drinks[i] = "coffee"
SmokesPallmallRearsBirds == \E i \in 1..5 : cigars[i] = "pm" /\ pets[i] = "bird"
YellowOwnerSmokesDunhill == \E i \in 1..5 : colors[i] = "yellow" /\ cigars[i] = "dh"
CenterDrinksMylk == drinks[3] = "mylk"
NorwegianFirstHouse == nationality[1] = "norwegian"
BlendSmokerLivesNextToCatOwner ==
    \E i \in 1..4 :
        \/ cigars[i] = "blend" /\ pets[i + 1] = "cat"
        \/ pets[i] = "cat" /\ cigars[i + 1] = "blend"
HorseKeeperLivesNextToDunhillSmoker ==
    \E i \in 1..4 :
        \/ cigars[i] = "dh" /\ pets[i + 1] = "horse"
        \/ pets[i] = "horse" /\ cigars[i + 1] = "dh"
BluemasterSmokerDrinksBeer == \E i \in 1..5 : cigars[i] = "bm" /\ drinks[i] = "beer"
GermanSmokesPrince == \E i \in 2..5 : nationality[i] = "german" /\ cigars[i] = "prince"
NorwegianLivesNextToBlueHouse == colors[2] = "blue" \* since the norwegian lives in the first house
BlendSmokerHasWaterDrinkingNeighbor ==
    \E i \in 1..4 :
        \/ cigars[i] = "blend" /\ drinks[i + 1] = "water"
        \/ drinks[i] = "water" /\ cigars[i + 1] = "blend"
------------------------------------------------------------
Init ==
    /\ drinks \in { p \in DRINKS : p[3] = "mylk" }
    /\ nationality \in { p \in NATIONALITIES : p[1] = "norwegian" }
    /\ colors \in { p \in COLORS : p[2] = "blue" }
    /\ pets \in PETS
    /\ cigars \in CIGARS
vars == <<nationality, colors, cigars, pets, drinks>>
Next ==
    UNCHANGED vars
Spec == Init /\ [][Next]_vars
Solution ==
    /\ BritLivesInTheRedHouse
    /\ SwedeKeepsDogs
    /\ DaneDrinksTea
    /\ GreenLeftOfWhite
    /\ GreenOwnerDrinksCoffee
    /\ SmokesPallmallRearsBirds
    /\ YellowOwnerSmokesDunhill
    /\ CenterDrinksMylk
    /\ NorwegianFirstHouse
    /\ BlendSmokerLivesNextToCatOwner
    /\ HorseKeeperLivesNextToDunhillSmoker
    /\ BluemasterSmokerDrinksBeer
    /\ GermanSmokesPrince
    /\ NorwegianLivesNextToBlueHouse
    /\ BlendSmokerHasWaterDrinkingNeighbor
FindSolution == ~Solution
============================================================
"##;

/// The one state a run reports, by variable, as the trace writes it.
fn solution(folder: &Folder) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(folder.file("word.json"))?;
    let word: serde_json::Value = serde_json::from_str(&text)?;
    let states = word["states"].as_array().ok_or("no states")?;
    assert_eq!(states.len(), 1, "a one-state word: {word}");
    Ok(states[0].clone())
}

#[test]
fn einstein_is_solved_and_its_controls_agree_with_core() -> Checked {
    let folder = Folder::new("einstein")?;
    std::fs::write(folder.file("Apalache.tla"), APALACHE)?;
    let cfg = "INVARIANT FindSolution\nSPECIFICATION Spec\n";
    // Core's bounded path (#1380) reports this one solution.
    let (status, row) = folder.check(EINSTEIN, cfg, 5)?;
    assert_eq!(status, Status::Violation, "{row:?}");
    assert_eq!(depth(&row), Some(0), "{row:?}");
    assert_eq!(row.get("trace_validated"), Some(&Json::Bool(true)));
    folder.replay()?;
    let state = solution(&folder)?;
    let found = state.to_string();
    for (var, values) in [
        (
            "nationality",
            r#"["norwegian","dane","brit","german","swede"]"#,
        ),
        ("colors", r#"["yellow","blue","red","green","white"]"#),
        ("drinks", r#"["water","tea","mylk","coffee","beer"]"#),
        ("cigars", r#"["dh","blend","pm","prince","bm"]"#),
        ("pets", r#"["cat","horse","bird","fish","dog"]"#),
    ] {
        assert!(
            found.contains(var) && found.contains(values),
            "{var} {values}: {state}"
        );
    }
    // The changed clue (the Brit lives in the yellow house) has Core's
    // other solution.
    let changed = EINSTEIN.replace(
        r#"nationality[i] = "brit" /\ colors[i] = "red""#,
        r#"nationality[i] = "brit" /\ colors[i] = "yellow""#,
    );
    let (status, row) = folder.check(&changed, cfg, 5)?;
    assert_eq!(status, Status::Violation, "{row:?}");
    folder.replay()?;
    let found = solution(&folder)?.to_string();
    assert!(
        found.contains(r#"["pm","blend","dh","prince","bm"]"#)
            && found.contains(r#"["bird","fish","cat","horse","dog"]"#),
        "{found}"
    );
    // A Brit in the first house contradicts the Norwegian there: no
    // initial state is a solution, and Core admits all 199,065,600.
    let impossible = EINSTEIN.replace(
        "Solution ==\n",
        "Solution ==\n    /\\ nationality[1] = \"brit\"\n",
    );
    assert_ne!(impossible, EINSTEIN);
    let (status, row) = folder.check(&impossible, cfg, 0)?;
    assert_eq!(status, Status::Success, "{row:?}");
    assert_eq!(text(&row, "verdict"), "bounded-safe");
    let admitted = format!("{:?}", row.get("completed_bounds"));
    assert!(admitted.contains("199065600"), "{admitted}");
    Ok(())
}
