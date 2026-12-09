//! Stage events for the differential ladder.
//!
//! Both engines can print one event per pipeline checkpoint for the same
//! request; a comparator stops at the first event that differs and so names
//! the stage at fault. The protocol is
//! `scripts/symbolic/differential/README.md`: the stages and their fields,
//! the order of a stream, and the control events.
//!
//! The engine reports to a [`Probe`]:
//!
//! - a binder says which model class it binds ([`Probe::begin`]);
//! - a pipeline says which stage is in progress ([`Probe::stage`]), so a
//!   refusal or a missing emitter is located (`at`);
//! - the emitter of a stage, in the `probe/` file of its area, builds the
//!   fields and reports them ([`Probe::event`]);
//! - a binder that gives up says why ([`Probe::failed`]): the next
//!   [`Probe::begin`] becomes a `retry` or `grow` event, or the driver ends
//!   the stream with a `refusal`.
//!
//! The default probe, [`Silent`], ignores all of it, and an emitter asks
//! [`Probe::enabled`] before it spends diagram walks on an event.
//!
//! Until the slice that owns a stage writes its emitter, the emitter is
//! [`unported`]: nothing without a probe, and with one the run stops there
//! with [`Error::NotPorted`], which the driver reports as the `unported`
//! event at the stage in progress. So the stream of a partly ported engine
//! agrees with the oracle's up to the first stage it cannot emit.
//!
//! [`Stream`] is the probe that writes the protocol's JSON lines. It adds
//! the envelope (`seq`, `index`, `entry`, `kind`, `revision`, `attempt`,
//! `trial`) to every event, and the driver of a run reports through it the
//! events no pipeline owns: `input`, `result`, `trace`, the control events
//! and `end`. Every `index` counts from 0 within its segment, and `end` is
//! always the last event, also after a refusal or `unported`. The emitters of
//! each area live in a file of their own under `probe/`, so the slice that
//! ports an area adds its events without touching this file.

use std::io::Write;

use sha2::{Digest, Sha256};

use crate::error::Error;
use crate::pyjson::Json;
use crate::pyrepr::{self, Key};
use crate::report::{Row, Status};
use crate::witness::Trace;

pub mod bind;
pub mod induction;
pub mod path;
pub mod permuted;
pub mod property;
pub mod recheck;
pub mod refine;
pub mod search;
pub mod whole;

/// Every stage in rank order: the `order` list of
/// `scripts/symbolic/differential/gates/H1.toml`.
pub const ORDER: &[&str] = &[
    "input",
    "constants",
    "assume",
    "spec",
    "layout.types",
    "layout.leaves",
    "whole.alphabets",
    "variables",
    "init",
    "constraint",
    "property",
    "witness",
    "effects",
    "partitions",
    "permutations",
    "whole.checks",
    "support",
    "certify",
    "sweep",
    "layer",
    "closure",
    "induction",
    "result",
    "trace",
    "end",
];

/// The control events. They belong to no segment and carry `at`, the stage
/// in progress.
pub const CONTROL: &[&str] = &["retry", "grow", "refusal", "unported"];

/// The stages written `stage[i]` in the protocol: their events carry
/// `index`.
pub const INDEXED: &[&str] = &[
    "assume",
    "layout.leaves",
    "whole.alphabets",
    "variables",
    "property",
    "witness",
    "effects",
    "partitions",
    "permutations",
    "certify",
    "sweep",
    "layer",
    "induction",
    "trace",
];

/// Receives the checkpoints of a run.
pub trait Probe {
    /// Whether events are wanted. Building one may cost diagram walks.
    fn enabled(&self) -> bool {
        false
    }

    /// A bind of a model of `kind` begins: `source`, `permuted`, `property`,
    /// `induction`, `path` or `whole`. Later events carry that kind, and the
    /// stage in progress is `constants`. The outermost binder calls this
    /// once, before anything that can refuse.
    fn begin(&mut self, kind: &'static str) {
        let _ = kind;
    }

    /// The stage in progress: the one whose event would come next.
    fn stage(&mut self, stage: &'static str) {
        let _ = stage;
    }

    /// One stage event with its fields. The probe adds the envelope and
    /// counts the index of a stage written `stage[i]`.
    fn event(&mut self, stage: &'static str, fields: &Row) {
        let _ = (stage, fields);
    }

    /// The bind in progress gave up with `error` at the stage in progress.
    fn failed(&mut self, error: &Error) {
        let _ = error;
    }

    /// The next inferred-layout trial of a property proof begins, because
    /// assignments left the layout of the last one: `escapes` is the
    /// protocol's `[variable, [keys]]` list. The binder calls this before
    /// [`Probe::begin`]; the first trial of a revision is not announced.
    fn trial(&mut self, escapes: &Json) {
        let _ = escapes;
    }

    /// Refinement request `number` of the revision begins and reads the
    /// document again. The first request, 0, is not announced.
    fn attempt(&mut self, number: usize) {
        let _ = number;
    }
}

/// The probe that ignores every event.
///
/// ```
/// use dive_symbolic::probe::{Probe, Silent};
///
/// assert!(!Silent.enabled());
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct Silent;

impl Probe for Silent {}

/// The body of a stage emitter whose slice has not landed: nothing without
/// a probe; with one, the stream stops at this stage.
///
/// ```
/// use dive_symbolic::probe::{self, Silent};
///
/// assert!(probe::unported(&Silent, "probe event constants").is_ok());
/// ```
///
/// # Errors
///
/// [`Error::NotPorted`] naming `area` when the probe wants events.
pub fn unported(probe: &dyn Probe, area: &'static str) -> Result<(), Error> {
    if probe.enabled() {
        Err(Error::not_ported(area))
    } else {
        Ok(())
    }
}

/// The lowercase hex SHA-256 of `bytes`: the `sha256` of an `input` event.
///
/// ```
/// use dive_symbolic::probe::digest;
///
/// assert!(digest(b"").starts_with("e3b0c442"));
/// ```
#[must_use]
pub fn digest(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        text.push(char::from(HEX[usize::from(byte >> 4)]));
        text.push(char::from(HEX[usize::from(byte & 15)]));
    }
    text
}

/// The probe that writes the protocol's stream, one JSON line per event.
///
/// The driver of a run opens each revision ([`Stream::revision`]), hands the
/// stream to the engine as its [`Probe`], reports what the engine returned
/// ([`Stream::row`] or [`Stream::failure`]) and closes with [`Stream::end`].
///
/// ```
/// use dive_symbolic::probe::Stream;
/// use dive_symbolic::{Error, Json};
///
/// let mut stream = Stream::new(Vec::new(), "flag", "source");
/// stream.revision(0, b"{}", &Json::Null);
/// stream.failure(&Error::not_ported("values"));
/// let text = String::from_utf8(stream.end(2)?)?;
/// let lines: Vec<&str> = text.lines().collect();
/// assert!(lines[0].starts_with(
///     r#"{"seq": 0, "stage": "input", "entry": "flag", "kind": "source", "revision": 0, "attempt": 0, "trial": 0, "sha256": "44136fa3"#
/// ));
/// assert_eq!(
///     lines[1],
///     r#"{"seq": 1, "stage": "unported", "entry": "flag", "kind": "source", "revision": 0, "attempt": 0, "trial": 0, "at": "constants", "feature": "values"}"#
/// );
/// assert!(lines[2].ends_with(r#""exit": 2}"#));
/// assert_eq!(lines.len(), 3);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Stream<W: Write> {
    out: W,
    seq: u64,
    entry: String,
    first_kind: &'static str,
    kind: &'static str,
    revision: usize,
    attempt: usize,
    trial: usize,
    stage: &'static str,
    /// The envelope of the segment in progress, and how many events of each
    /// indexed stage it has.
    segment: Option<(&'static str, usize, usize, usize)>,
    counts: Vec<(&'static str, u64)>,
    /// Where a bind gave up, until the next bind or the driver says what
    /// became of it.
    pending: Option<(&'static str, Error)>,
    input: Row,
    broken: Option<String>,
}

impl<W: Write> Stream<W> {
    /// A stream for corpus entry `entry` whose driver binds a model of
    /// `first_kind` first.
    pub fn new(out: W, entry: &str, first_kind: &'static str) -> Self {
        Self {
            out,
            seq: 0,
            entry: entry.to_owned(),
            first_kind,
            kind: first_kind,
            revision: 0,
            attempt: 0,
            trial: 0,
            stage: "input",
            segment: None,
            counts: Vec::new(),
            pending: None,
            input: Row::new(),
            broken: None,
        }
    }

    /// The index of the next event of `stage` in the segment in progress.
    fn index(&mut self, stage: &'static str) -> u64 {
        if let Some((_, count)) = self.counts.iter_mut().find(|(name, _)| *name == stage) {
            *count += 1;
            return *count - 1;
        }
        self.counts.push((stage, 1));
        0
    }

    fn write(&mut self, stage: &str, fields: &Row) {
        let envelope = (self.kind, self.revision, self.attempt, self.trial);
        if CONTROL.contains(&stage) || stage == "end" {
            self.segment = None;
        } else if self.segment != Some(envelope) {
            self.segment = Some(envelope);
            self.counts.clear();
        }
        let mut event = Row::new();
        event.insert("seq", self.seq).insert("stage", stage);
        if let Some(indexed) = INDEXED.iter().find(|name| **name == stage) {
            let index = self.index(indexed);
            event.insert("index", index);
        }
        event
            .insert("entry", self.entry.as_str())
            .insert("kind", self.kind)
            .insert("revision", self.revision)
            .insert("attempt", self.attempt)
            .insert("trial", self.trial);
        for (key, value) in fields.iter() {
            event.insert(key, value.clone());
        }
        self.seq += 1;
        let written = event
            .dumps()
            .map_err(|error| error.to_string())
            .and_then(|line| writeln!(self.out, "{line}").map_err(|error| error.to_string()));
        if let Err(error) = written {
            self.broken.get_or_insert(error);
        }
    }

    /// Says what became of a bind that gave up, in the envelope of the bind
    /// of `kind` that follows it.
    fn announce(&mut self, kind: &'static str) {
        self.kind = kind;
        let Some((at, error)) = self.pending.take() else {
            return;
        };
        let mut fields = Row::new();
        fields.insert("at", at);
        if let Error::Grow(coords) = &error {
            // The members are the Python reprs of `(path, member)` pairs.
            let members: Result<Vec<String>, Error> = coords
                .iter()
                .map(|coord| {
                    pyrepr::repr(&Key::Tuple(vec![
                        Key::Tuple(coord.path.clone()),
                        coord.key.clone(),
                    ]))
                })
                .collect();
            match members {
                Ok(mut members) => {
                    members.sort();
                    fields.insert("members", members);
                    self.write("grow", &fields);
                }
                Err(Error::NotPorted(area)) => {
                    fields.insert("feature", area);
                    self.write("unported", &fields);
                }
                Err(other) => {
                    self.broken.get_or_insert(other.to_string());
                }
            }
            return;
        }
        let (cause, reason) = match &error {
            Error::NeedsValuePermutation(reason) => ("value-permutation", reason.clone()),
            // Python's ChangedRelation carries no text.
            Error::ChangedRelation => ("changed-relation", String::new()),
            other if kind == "whole" => ("whole-values", other.to_string()),
            other => ("restart", other.to_string()),
        };
        let mut fields = Row::new();
        fields
            .insert("cause", cause)
            .insert("at", at)
            .insert("reason", reason)
            .insert("class", "named");
        self.write("retry", &fields);
    }

    fn open(&mut self) {
        self.announce(self.first_kind);
        let input = self.input.clone();
        self.write("input", &input);
        self.stage = "constants";
    }

    /// Revision `index` begins: the driver read `document`, the exporter's
    /// bytes, under the request's `options`.
    pub fn revision(&mut self, index: usize, document: &[u8], options: &Json) {
        self.revision = index;
        self.attempt = 0;
        self.trial = 0;
        let mut input = Row::new();
        input
            .insert("sha256", digest(document))
            .insert("bytes", document.len())
            .insert("options", options.clone());
        self.input = input;
        self.open();
    }

    /// The driver has a row for the revision and, with a counterexample, its
    /// trace. A row without a result (`unsupported`, `stopped`, `error`) is
    /// the `refusal` event with the row's other fields; any other row is
    /// `result`, followed by one `trace[i]` per state.
    pub fn row(&mut self, row: &Row, trace: Option<&Trace>) {
        let verdict = row.get("verdict").and_then(Json::as_str);
        if let Some(verdict @ ("unsupported" | "stopped" | "error")) = verdict {
            let at = self.pending.take().map_or(self.stage, |(at, _)| at);
            let mut extra = row.clone();
            extra.remove("verdict");
            let reason = extra.remove("reason").unwrap_or_else(|| Json::from(""));
            let mut fields = Row::new();
            fields
                .insert("at", at)
                .insert("verdict", verdict)
                .insert("reason", reason)
                .insert("class", "named");
            if extra.iter().next().is_some() {
                fields.insert("row", extra.to_json());
            }
            self.write("refusal", &fields);
            return;
        }
        self.pending = None;
        self.stage = "result";
        let mut reported = row.clone();
        reported.remove("trace");
        let mut fields = Row::new();
        fields.insert("row", reported.to_json());
        self.write("result", &fields);
        for state in trace.map_or(&[][..], |trace| trace.states.as_slice()) {
            let mut fields = Row::new();
            fields.insert("values", Json::Object(state.clone()));
            self.write("trace", &fields);
        }
    }

    /// The driver gave up with `error`: the `unported` event when a part of
    /// the engine is missing, else `refusal` with `verdict`. Both are located
    /// at the stage that was in progress.
    pub fn refuse(&mut self, verdict: &str, error: &Error) {
        let at = self.pending.take().map_or(self.stage, |(at, _)| at);
        let mut fields = Row::new();
        fields.insert("at", at);
        if let Error::NotPorted(area) = error {
            fields.insert("feature", *area);
            self.write("unported", &fields);
        } else {
            fields
                .insert("verdict", verdict)
                .insert("reason", error.to_string())
                .insert("class", "named");
            self.write("refusal", &fields);
        }
    }

    /// [`Stream::refuse`] with the verdict of the error's status, as the
    /// driver of a session reports it.
    pub fn failure(&mut self, error: &Error) {
        let verdict = match error.status() {
            Status::Stopped => "stopped",
            Status::Unsupported => "unsupported",
            Status::Success | Status::Violation | Status::Error => "error",
        };
        self.refuse(verdict, error);
    }

    /// Writes `end` with the driver's exit status and returns the writer.
    ///
    /// # Errors
    ///
    /// The first failure to encode or write an event, as text.
    pub fn end(mut self, exit: u8) -> Result<W, String> {
        let mut fields = Row::new();
        fields.insert("exit", u64::from(exit));
        self.write("end", &fields);
        if let Err(error) = self.out.flush() {
            self.broken.get_or_insert(error.to_string());
        }
        match self.broken {
            Some(error) => Err(error),
            None => Ok(self.out),
        }
    }
}

impl<W: Write> Probe for Stream<W> {
    fn enabled(&self) -> bool {
        true
    }

    fn begin(&mut self, kind: &'static str) {
        self.announce(kind);
        self.stage = "constants";
    }

    fn stage(&mut self, stage: &'static str) {
        self.stage = stage;
    }

    fn event(&mut self, stage: &'static str, fields: &Row) {
        self.write(stage, fields);
    }

    fn failed(&mut self, error: &Error) {
        // The innermost binder reports first; its callers pass the same
        // error on.
        if self.pending.is_none() {
            self.pending = Some((self.stage, error.clone()));
        }
    }

    fn trial(&mut self, escapes: &Json) {
        self.trial += 1;
        if self.pending.is_none() {
            let mut fields = Row::new();
            fields
                .insert("cause", "layout-growth")
                .insert("at", self.stage)
                .insert("escapes", escapes.clone());
            self.write("retry", &fields);
        }
    }

    fn attempt(&mut self, number: usize) {
        self.attempt = number;
        self.trial = 0;
        self.open();
    }
}

#[cfg(test)]
mod tests {
    use super::{CONTROL, INDEXED, ORDER, Probe, Stream, unported};
    use crate::error::Error;
    use crate::pyjson::Json;
    use crate::report::Row;

    struct Wanted;

    impl Probe for Wanted {
        fn enabled(&self) -> bool {
            true
        }
    }

    #[test]
    fn a_missing_emitter_stops_a_probed_run_only() {
        assert!(matches!(
            unported(&Wanted, "probe event constants"),
            Err(Error::NotPorted("probe event constants"))
        ));
        assert_eq!(ORDER.first(), Some(&"input"));
        assert_eq!(ORDER.last(), Some(&"end"));
        assert!(CONTROL.iter().all(|stage| !ORDER.contains(stage)));
        assert!(INDEXED.iter().all(|stage| ORDER.contains(stage)));
    }

    fn lines(stream: Stream<Vec<u8>>, exit: u8) -> Result<Vec<String>, String> {
        let text = String::from_utf8(stream.end(exit)?).map_err(|error| error.to_string())?;
        Ok(text.lines().map(str::to_owned).collect())
    }

    /// The fields of an event line, after the envelope.
    fn fields(line: &str) -> &str {
        line.split_once(r#""trial": 0, "#)
            .map_or(line, |(_, fields)| fields)
    }

    #[test]
    fn an_index_counts_from_zero_in_each_segment() -> Result<(), String> {
        let mut stream = Stream::new(Vec::new(), "e", "source");
        stream.revision(0, b"x", &Json::Null);
        stream.begin("source");
        let none = Row::new();
        stream.event("assume", &none);
        stream.event("spec", &none);
        stream.event("assume", &none);
        // A retry with another model class ends the segment.
        stream.stage("layout.types");
        stream.failed(&Error::NeedsValuePermutation("records".to_owned()));
        stream.begin("permuted");
        stream.event("assume", &none);
        let lines = lines(stream, 0)?;
        let heads: Vec<&str> = lines
            .iter()
            .map(|line| line.split_once(r#", "entry""#).map_or("", |(head, _)| head))
            .collect();
        assert_eq!(
            heads,
            [
                r#"{"seq": 0, "stage": "input""#,
                r#"{"seq": 1, "stage": "assume", "index": 0"#,
                r#"{"seq": 2, "stage": "spec""#,
                r#"{"seq": 3, "stage": "assume", "index": 1"#,
                r#"{"seq": 4, "stage": "retry""#,
                r#"{"seq": 5, "stage": "assume", "index": 0"#,
                r#"{"seq": 6, "stage": "end""#,
            ]
        );
        assert!(lines[4].contains(r#""kind": "permuted""#), "{}", lines[4]);
        assert_eq!(
            fields(&lines[4]),
            r#""cause": "value-permutation", "at": "layout.types", "reason": "records", "class": "named"}"#
        );
        Ok(())
    }

    #[test]
    fn a_refusal_is_located_where_the_bind_gave_up() -> Result<(), String> {
        let mut stream = Stream::new(Vec::new(), "e", "source");
        stream.revision(0, b"x", &Json::Null);
        stream.begin("source");
        stream.stage("init");
        let error = Error::refusal("empty Init");
        stream.failed(&error);
        stream.stage("layer");
        stream.failure(&error);
        let lines = lines(stream, 2)?;
        assert_eq!(
            fields(&lines[1]),
            r#""at": "init", "verdict": "unsupported", "reason": "empty Init", "class": "named"}"#
        );
        assert_eq!(fields(&lines[2]), r#""exit": 2}"#);
        Ok(())
    }

    #[test]
    fn a_refinement_attempt_reads_the_document_again() -> Result<(), String> {
        let mut stream = Stream::new(Vec::new(), "e", "source");
        stream.revision(1, b"x", &Json::Null);
        stream.begin("source");
        stream.stage("layer");
        stream.failed(&Error::ChangedRelation);
        stream.attempt(1);
        let lines = lines(stream, 0)?;
        assert!(
            lines[1].contains(r#""stage": "retry""#) && lines[1].contains(r#""attempt": 1"#),
            "{}",
            lines[1]
        );
        assert!(
            lines[1].ends_with(
                r#""cause": "changed-relation", "at": "layer", "reason": "", "class": "named"}"#
            ),
            "{}",
            lines[1]
        );
        assert!(
            lines[2].contains(r#""stage": "input""#) && lines[2].contains(r#""revision": 1"#),
            "{}",
            lines[2]
        );
        Ok(())
    }

    #[test]
    fn a_row_without_a_result_is_a_refusal_with_its_other_fields() -> Result<(), String> {
        let mut stream = Stream::new(Vec::new(), "e", "source");
        stream.revision(0, b"x", &Json::Null);
        stream.stage("layer");
        let mut row = Row::terminal(&Error::refusal("outside finite layout"));
        row.insert("refinement_rounds", 2_u64);
        stream.row(&row, None);
        let mut result = Row::new();
        result
            .insert("verdict", "success")
            .insert("trace", Json::Null);
        stream.row(&result, None);
        let lines = lines(stream, 0)?;
        assert_eq!(
            fields(&lines[1]),
            r#""at": "layer", "verdict": "unsupported", "reason": "outside finite layout", "class": "named", "row": {"refinement_rounds": 2}}"#
        );
        assert_eq!(fields(&lines[2]), r#""row": {"verdict": "success"}}"#);
        Ok(())
    }
}
