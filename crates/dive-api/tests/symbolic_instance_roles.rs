//! Symbolic paths over roles reached through `INSTANCE`: plain renamings are
//! read through, any other substitution keeps a named refusal.

use std::path::{Path, PathBuf};

use dive_api::symbolic::{self, CheckRequest, Json, Outcome, PathReceipt, Replay, Revision, Row, Status, Strategy};

type Checked = Result<(), Box<dyn std::error::Error>>;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!("dive-instance-roles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)?;
        std::fs::write(path.join("Counter.tla"), COUNTER)?;
        Ok(Self(path))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Writes `Wrap.tla` and `Wrap.cfg` and checks bounds 0..=5.
    fn check(&self, module: &str, cfg: &str) -> Result<(Status, Row), Box<dyn std::error::Error>> {
        std::fs::write(self.file("Wrap.tla"), module)?;
        std::fs::write(self.file("Wrap.cfg"), cfg)?;
        let mut request = CheckRequest::new(
            self.file("Wrap.tla"),
            self.file("Wrap.cfg"),
            Strategy::symbolic_path(vec![5], None, PathReceipt::default()),
        );
        request.type_invariant = Some("TypeOK".to_owned());
        request.trace = Some(self.file("word.json"));
        let mut rows = Vec::new();
        let outcome = symbolic::check(&request, &mut |row| rows.push(row.clone()))?;
        let Outcome::Done(status) = outcome else {
            return Err(format!("no row: {outcome:?}").into());
        };
        let row = rows.pop().ok_or("no row")?;
        Ok((status, row))
    }

    /// Replays the written word against the wrapper, independently of the
    /// check.
    fn replay(&self, row: &Row) -> Checked {
        assert!(std::fs::read_to_string(self.file("word.json"))?.contains("dive-trace"));
        let word = row.get("trace").ok_or("no word in the row")?;
        let revision = Revision::new(self.file("Wrap.tla"), self.file("Wrap.cfg"));
        symbolic::validate_trace(&revision, word, Replay::Tlc).map_err(|e| format!("{e:?}"))?;
        Ok(())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const COUNTER: &str = r"---- MODULE Counter ----
EXTENDS Naturals
CONSTANT N
VARIABLE x
Init == x = 0
Next == x' = (x + 1) % N
Spec == Init /\ [][Next]_x
TypeOK == x \in 0..4
Safe == x # 3
====
";

fn text(row: &Row, key: &str) -> String {
    row.get(key).and_then(Json::as_str).unwrap_or_default().to_owned()
}

fn depth(row: &Row) -> Option<i64> {
    row.get("path_depth").and_then(Json::as_int).and_then(|d| i64::try_from(d).ok())
}

fn ending(row: &Row) -> String {
    row.get("ending")
        .and_then(|e| e.get("name"))
        .and_then(Json::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn unnamed_renaming_instances_check_their_roles() -> Checked {
    let folder = Folder::new("renaming")?;
    let wrap = "---- MODULE Wrap ----\nEXTENDS Naturals\nCONSTANT N\nVARIABLE x\nINSTANCE Counter\n====\n";
    // Core reaches x = 3 after three steps with N = 5.
    for cfg in [
        "CONSTANT N = 5\nINIT Init\nNEXT Next\nINVARIANT TypeOK Safe\n",
        "CONSTANT N = 5\nSPECIFICATION Spec\nINVARIANT TypeOK Safe\n",
    ] {
        let (status, row) = folder.check(wrap, cfg)?;
        assert_eq!(status, Status::Violation, "{cfg}: {row:?}");
        assert_eq!(depth(&row), Some(3), "{row:?}");
        assert_eq!(ending(&row), "Safe");
        assert_eq!(row.get("trace_validated"), Some(&Json::Bool(true)));
        folder.replay(&row)?;
    }
    // With N = 3 the counter never reaches 3, so the length-five bound holds.
    let (status, row) = folder.check(wrap, "CONSTANT N = 3\nINIT Init\nNEXT Next\nINVARIANT TypeOK Safe\n")?;
    assert_eq!(status, Status::Success, "{row:?}");
    assert_eq!(text(&row, "verdict"), "bounded-safe");
    // The explicit `WITH x <- x, N <- N` is the same renaming.
    let explicit = wrap.replace("INSTANCE Counter", "INSTANCE Counter WITH x <- x, N <- N");
    let (status, row) = folder.check(&explicit, "CONSTANT N = 5\nINIT Init\nNEXT Next\nINVARIANT TypeOK Safe\n")?;
    assert_eq!(status, Status::Violation, "{row:?}");
    assert_eq!(depth(&row), Some(3));
    folder.replay(&row)?;
    Ok(())
}

#[test]
fn a_named_renaming_instance_is_read_through() -> Checked {
    let folder = Folder::new("named")?;
    let wrap = "---- MODULE Wrap ----\nEXTENDS Naturals\nCONSTANT N\nVARIABLE x\nC == INSTANCE Counter\n\
                Init == C!Init\nNext == C!Next\nTypeOK == C!TypeOK\nSafe == C!Safe\n====\n";
    let (status, row) = folder.check(wrap, "CONSTANT N = 5\nINIT Init\nNEXT Next\nINVARIANT TypeOK Safe\n")?;
    assert_eq!(status, Status::Violation, "{row:?}");
    assert_eq!(depth(&row), Some(3));
    folder.replay(&row)?;
    Ok(())
}

#[test]
fn instances_with_different_captures_keep_a_named_refusal() -> Checked {
    let folder = Folder::new("captures")?;
    // Conflating the two values of N would change the answer: with N = 2 the
    // counter stays below 3, with N = 5 it reaches 3.
    let pair = "---- MODULE Wrap ----\nEXTENDS Naturals\nVARIABLE x\n\
                Slow == INSTANCE Counter WITH N <- 2\nFast == INSTANCE Counter WITH N <- 5\n\
                Init == Slow!Init\nNext == Slow!Next\nTypeOK == Fast!TypeOK\nSafe == Fast!Safe\n====\n";
    let renamed = "---- MODULE Wrap ----\nEXTENDS Naturals\nCONSTANT N\nVARIABLE y\n\
                   INSTANCE Counter WITH x <- y\n====\n";
    for (module, cfg) in [
        (pair, "INIT Slow!Init\nNEXT Slow!Next\nINVARIANT Fast!TypeOK Fast!Safe\n"),
        (pair, "INIT Init\nNEXT Next\nINVARIANT TypeOK Safe\n"),
        (renamed, "CONSTANT N = 5\nINIT Init\nNEXT Next\nINVARIANT TypeOK Safe\n"),
    ] {
        let (status, row) = folder.check(module, cfg)?;
        assert_eq!(status, Status::Unsupported, "{cfg}: {row:?}");
        let reason = text(&row, "reason");
        assert!(
            reason.contains("unsupported captured role") || reason.contains("instantiated"),
            "{cfg}: {reason}"
        );
    }
    Ok(())
}

#[test]
fn the_exported_document_has_no_substitution_left() -> Checked {
    let folder = Folder::new("document")?;
    std::fs::write(
        folder.file("Wrap.tla"),
        "---- MODULE Wrap ----\nEXTENDS Naturals\nCONSTANT N\nVARIABLE x\nINSTANCE Counter\n====\n",
    )?;
    std::fs::write(folder.file("Wrap.cfg"), "CONSTANT N = 5\nINIT Init\nNEXT Next\nINVARIANT TypeOK Safe\n")?;
    let input = symbolic::export_file(
        Path::new(&folder.file("Wrap.tla")),
        Path::new(&folder.file("Wrap.cfg")),
        symbolic::InputFormat::Safety,
    )?;
    let names: Vec<_> = input.invariants.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["TypeOK", "Safe"]);
    let json = serde_json::to_string(&input)?;
    assert!(!json.contains("SubstRef"), "{json}");
    Ok(())
}
