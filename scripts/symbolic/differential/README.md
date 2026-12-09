# Symbolic probe protocol

The Rust port of the symbolic engine is checked against the Python engine one
pipeline checkpoint at a time. A *probe* runs one request and prints one JSON
object per checkpoint; `compare.py` walks two such streams and stops at the
first event that differs. This file is the whole contract: a second emitter
can be written from it without reading `probe.py`. `compare.py selftest`
checks the stage tables and the sequences below against the real stream of
every corpus entry.

```
scripts/symbolic/differential/
  probe.py        the Python engine's emitter
  compare.py      run, diff, selftest, list
  rowdiff.py      the checker rows of both engines, compared
  volatile.toml   fields that are never compared
  corpus/*.toml   corpus entries, one file per slice
  gates/*.toml    stage order, required agreement and planted mutations, one file per slice
  rows/*.toml     checker invocations whose rows both engines must agree on
  normalize/*.toml  declared differences between the engines' rows
```

A slice adds `corpus/<slice>.toml` and `gates/<slice>.toml`, and
`rows/<slice>.toml` and `normalize/<slice>.toml` when it has them. The tools
read every file in those directories, so a slice does not edit another
slice's file or the tools.

The Rust emitter is `crates/dive-symbolic/examples/probe.rs`, built with
`cargo build --release --locked -p dive-symbolic --example probe`.
`scripts/symbolic/run-differential.sh` runs the self-test and the ladder as
its `probe_selftest` and `probe_ladder` tests.

## Running

```sh
py=target/symbolic-python/bin/python
$py scripts/symbolic/differential/compare.py selftest
$py scripts/symbolic/differential/compare.py run --right "$PWD/target/release/examples/probe"
$py scripts/symbolic/differential/compare.py run --slice H3 --entry kvs-small --dump target/probe-dump
$py scripts/symbolic/differential/compare.py diff left.jsonl right.jsonl --through witness
```

`run` builds each corpus entry in a work directory, exports its revisions with
`symbolic_input`, runs the `--left` and `--right` commands (both default to
`probe.py`) with the request path appended and that directory as the working
directory, and compares their standard output. Leading `NAME=VALUE` words of a
command set its environment. The exit status is 0 for agreement, 1 for a
divergence or an entry that is not where its gate says, and 2 when a probe or
the harness failed. `--mode` is `port` when `--right` names another emitter
and `self` otherwise.

`selftest` runs `probe.py` against itself under two hash seeds over the whole
corpus, checks each stream against this file, runs each `[[mutation]]` of the
gate files and requires it to be reported at its declared event, and then
gives the comparator streams it must not pass: empty and truncated streams,
differences behind a gate's stage in a later pass, differences in state
variables whose names look like timing fields, and port streams that are
empty, behind their gate, ahead of it, cut off without `unported` or wrong
before it.

## Request

A probe is called as `PROBE [options] request.json`. Relative paths are
relative to the request file.

```json
{"entry": "kvs-small", "kind": "source",
 "options": {"type_invariant": "TCTypeOK"},
 "revisions": [{"module": "MCKVS.tla", "config": "MCKVSSafetySmall.cfg", "document": "revision-0.json"}]}
```

`document` is the exporter's output for that module and configuration
(`dive-symbolic-input-v2`), read as bytes. More than one revision is one
session: the first is checked and the rest are rechecks in the same manager,
as `--recheck` does.

| option | meaning |
| --- | --- |
| `type_invariant` | layout invariant; default `TypeInvariant`, and none for kind `property` |
| `order_by_path`, `single_partition`, `prove_inductive` | the checker flags of the same name |
| `refine_domains` | set-domain refinement; each worker request is an attempt |
| `property` | the invariant to prove (kind `property`) or the safety property (kind `induction`) |
| `layout`, `candidate` | named induction's layout and candidate operators |
| `path_bound`, `k_induction` | the list of path bounds and the induction length (kind `path`) |

The request `kind` selects the driver: `source`, `permuted` and `whole` run
the reachability driver, which binds the bit-level source model first and
falls back as the engine does; `property` runs the property proof, `path` the
symbolic path check and `induction` the named-induction check.

## Stream

UTF-8 JSON Lines on standard output, one event per line, in the order the
engine reaches the checkpoints. The last event is always `end`, also after a
refusal or `unported`. Every event has the envelope

| field | type | meaning |
| --- | --- | --- |
| `seq` | integer | position in the stream from 0; never compared |
| `stage` | string | the checkpoint |
| `index` | integer | present exactly on the stages written `stage[i]` below |
| `entry` | string | the request's `entry` |
| `kind` | string | the model class bound at this point: `source`, `permuted`, `property`, `induction`, `path` or `whole` |
| `revision` | integer | index into `revisions` |
| `attempt` | integer | refinement worker request within the revision, from 0; 0 without refinement |
| `trial` | integer | inferred-layout trial of a property proof, from 0; 0 elsewhere |

followed by the stage's fields. A `note` field may be present on any event. It
is diagnostic provenance, shown in a divergence report and never compared.
`compare.py` compares everything else structurally, so a new stage or field
needs no comparator change, only a line in a gate file.

A *segment* is a maximal run of stage events with the same `kind`, `revision`,
`attempt` and `trial`; a control event also ends the segment before it. Every
`index` counts from 0 within its segment: the k-th event of a stage in a
segment has index k, also when other stages come between (`certify[0]`,
`sweep[0]`, `sweep[1]`, `certify[1]`).

### Encodings

- **Integers** are JSON numbers of any size (state counts exceed 64 bits).
  There are no floats outside dropped timing fields. `true` and `1` differ.
- **A Boolean function** is `"T"`, `"F"`, or
  `{"hash": HEX, "nodes": N, "support": [names]}`.
  - `hash` is the lowercase hex of `H(f)`, defined on the reduced ordered
    diagram of `f` in the manager's current variable order. Call `f` *regular*
    when it is true under the assignment that sets every variable to 1. Then
    `H(TRUE) = SHA256("T")`; for a regular non-constant `f` with top variable
    `v`, `H(f) = SHA256("B" || ascii(v) || H(f[v:=0]) || H(f[v:=1]))`; and for
    any other `f`, `H(f) = SHA256("N" || H(NOT f))`. The inner hashes are the
    32 raw bytes. In a package with complement edges and a regular high edge
    (CUDD), this is a walk of the stored graph: `"N"` for a complemented
    edge, `"B"` for a node.
  - `nodes` is the number of distinct nodes of that complement-edge diagram,
    counting the terminal: a single variable is 2.
  - `support` lists the variables the function depends on, by level.
- **A finite value key** is the Python `repr` of the engine's value. A model
  value is a string (`'p1'`). Every other value is a tagged tuple:
  `('int', 3)`, `('string', 'idle')`, `('boolean', True)`,
  `('record', (('body', ('string', 'v')), ('key', ('int', 0))))`,
  `('tuple', (...))`, and `('padding', 3)` for the unused
  codes of a scalar field. `repr` writes strings in single quotes (double
  quotes when the text contains `'` and no `"`), a one-element tuple as
  `(x,)`, and booleans as `True` and `False`.
- **An engine value** is one of
  `{"bdd": F}`,
  `{"atom": [[key, F], ...]}` (a scalar: one guard per alternative),
  `{"members": [[key, F], ...], "enumeration": E}` (a set: one membership
  condition per element, in the engine's element order; `E` is `UNIQUE`,
  `REDUCIBLE` or `UNPROVED`, the engine's record of whether enumerating the
  set can repeat an element),
  `{"function": [[key, value], ...]}`,
  `{"function_space": [domain, codomain]}`, `{"powerset": domain}` or
  `{"integer_update": [relative, value]}`.
- **A bit map** (`change`, `update`, `rename` of a permutation) is a list of
  `[bit name, F]` pairs sorted by the bit name as a string, so `b10` sorts
  before `b2`.

### Stages

*Batch* stages are emitted together once the step that produces them has
finished, so a refusal inside that step leaves none of them in the stream.
The third column lists every field; one written `name?` may be absent.

| stage | kinds | fields | meaning |
| --- | --- | --- | --- |
| `input` | source, property, induction, path | `sha256`, `bytes`, `options` | digest and length of the document and the request's options, each time the engine reads the document: once per revision, and again for each refinement attempt |
| `constants` | source, permuted, property, induction, path | `constants`, `overrides` | engine values of the configured constants in document order; overrides as `[definition index, value]` |
| `assume[i]` | source, permuted, property, induction, path | `name`, `value` | each `ASSUME` in document order |
| `spec` | source, permuted, property, induction, path | `name` | the checked `SPECIFICATION`, or null |
| `layout.types` | source, permuted, property, induction, path | `types`, `atoms`, `whole_domains` | `[variable, engine value]` in declaration order; the keys of the permuted model values; `[path keys, engine value]` of refined set domains |
| `layout.leaves[i]` (batch) | source, permuted, property, induction, path | `path`, `bits`, `choices`, `group`, `role` | one per layout field in allocation order: keys from the variable name inward, bit names in field order, keys of a scalar's alternatives including padding (null for a membership bit), cluster index or -1, symmetry lane or -1. The note carries the engine's sort key |
| `whole.alphabets[i]` | whole | `variable`, `bits`, `values` | one per variable: its bit names and its alphabet in code order, each value as nested `[tag, payload]` lists with tags `int`, `str`, `bool`, `record` and `set` |
| `variables[i]` (batch) | all | `name`, `level`, `next_level`, `group`, `role` | one per state bit in allocation order: levels of the bit and its primed copy, group, and `[lane, slot]` or null |
| `init` | source, permuted, property, induction, path | `initial`, `generated`, `missing` | initial states, initial witnesses before deduplication, keys of refined members Init needs |
| `init` | whole | `initial` | initial states |
| `constraint` | source, permuted, property, induction, path | `constraint` | the conjunction of the configured constraints |
| `property[i]` (batch) | source, permuted, property, induction, path | `name`, `predicate` | in the order the engine checks them |
| `witness[i]` | source, permuted, property, induction, path | `guard`, `assigned`, `change` | one per enumerated action witness of `Next`, in enumeration order: its guard, the variables assigned in assignment order, and the bit map of the bits whose next value is not the bit itself. The note names the expression path, operators and binder values |
| `effects[i]` (batch) | all | `guard`, `update` | the merged action list; witnesses with equal updates are merged in first-seen order |
| `partitions[i]` (batch) | source, permuted, property, path, whole | `effects`, `parts` | one per distinct update in first-seen order: indices into `effects`, and `[{"relation": F, "quantify": [bits], "rename": [[primed, bit], ...]}]` in image order |
| `permutations[i]` (batch) | permuted | `permutation`, `rename` | image of each atom index, and the bit map of that permutation |
| `whole.checks` | whole | `checks` | `[name, F]` successor obligations |
| `support` | property | `bits` | the property's cone of influence, by level |
| `certify[k]` | property | `candidate`, `checked`, `failed`, `obligations` | one induction check: candidate states, obligations reused, the failed obligation's name or null, obligation count or null |
| `sweep[n]` | property | `reached` | the states closure sweep `n` checks |
| `layer[d]` (batch) | source, permuted, property, whole | `frontier`, `reached` | depth `d`, initial states at 0; on a violation the layers end at the violating one |
| `layer[d]` | path | `frontier` | each exact-depth layer as it is computed, initial states at 0 |
| `closure` | source, permuted | `reached`, `depth` | refinement: the admitted closure |
| `induction[d]` | path | `frontier` | each step of the k-induction chain |
| `result` | all | `row` | the engine's report row without its `trace` |
| `trace[i]` | all | `values` | each witness state, as in the row's `dive-trace` |
| `end` | all | `exit` | the driver's status: 0 success, 1 violation, 2 unsupported or inconclusive, 3 error, 4 stopped |

### Sequences

The stages of one segment, per kind. `*` is any number, `+` one or more, `?`
optional. A segment that a control event cuts short is a prefix of its line.

```sequences
source:    input constants assume* spec layout.types layout.leaves* variables* init constraint property* witness* effects* partitions* layer* closure? result trace*
permuted:  constants assume* spec layout.types layout.leaves* variables* init constraint property* witness* effects* partitions* permutations* layer* closure? result trace*
property:  input? constants assume* spec layout.types layout.leaves* variables* init constraint property* witness* effects* partitions* support certify (sweep+ certify?)? layer* result trace*
induction: input constants assume* spec layout.types layout.leaves* variables* init constraint property* witness* effects* result
path:      input constants assume* spec layout.types layout.leaves* variables* init constraint property* witness* effects* partitions* layer+ induction* result trace*
whole:     (whole.alphabets+ variables+ init effects* partitions* whole.checks layer*)? result trace*
```

- A session repeats this for each revision, and `end` follows the last one.
- A segment begins with `input` unless a `retry` with cause
  `value-permutation`, `whole-values` or `layout-growth` opened it: those
  rebind the document already read. So `permuted` and `whole` segments never
  have `input`, their `constants` and `spec` having been emitted under kind
  `source`, and a property trial after the first starts at `constants`.
- `layer` events of the bit-level kinds are the layers the revision's model
  holds when its search returns. A revision that reuses its predecessor's
  search (`reused: true`) emits every kept layer again.
- A `whole` revision answered from the previous revision's kept closure emits
  only `retry` and `result`.
- Under refinement a pass that needs no ordered layers emits `closure` alone;
  one that keeps layers emits `layer` events and then `closure`; a pass that
  ends in a witness emits `layer` events only.
- In a property proof `certify[0]` checks the configured invariants; when it
  fails the closure runs its sweeps, and `certify[1]` checks the closure
  unless a sweep found a violation, in which case the `layer` events are the
  witness's layers.

### Control events

These are not stage events of a segment. Each carries `at`, the stage in
progress: the stage whose event would have come next.

| stage | kinds | fields | meaning |
| --- | --- | --- | --- |
| `retry` | all | `cause`, `at`, `reason?`, `class?`, `escapes?` | another bind takes over. Causes: `value-permutation` (the permuted model replaces the source model), `whole-values` (the whole-value model does), `changed-relation` and `restart` (the refinement worker starts again), all with `reason` and `class`; and `layout-growth` (the next property trial) with `escapes` as `[variable, [keys]]` and `at` equal to `support` |
| `grow` | all | `at`, `members` | a refinement attempt begins with these members added: sorted keys of `(path, member)` pairs |
| `refusal` | all | `at`, `verdict`, `reason`, `class`, `row?` | the driver gave up; `end` follows. `verdict` is `unsupported`, `stopped`, `error` or `inconclusive`; `row` holds any other fields of the refusing row |
| `unported` | all | `at`, `feature?` | an emitter that does not implement the next stage stops here; `end` follows |

`retry` and `grow` are emitted in the envelope of the attempt they begin, so a
`retry` to another model class already has the new `kind`. `class` is `named`
when the engine words the reason itself and `accidental` when the text is a
Python exception's. An accidental refusal is compared by `at` and `verdict`
only.

### Orders the port must reproduce

- A set built by `\cup`, `\cap`, `\` or `IF` lists the left operand's members
  first, then the new members of the right operand. This is the binder order
  of `\E x \in S`, so it decides the witness order, and through the
  first-fit grouping of witnesses with disjoint guards it also decides the
  merged action guards of `effects`.
- Static sets (index domains, scalar alternatives) are ordered by the `repr`
  of their keys.
- Bit maps and update identity use the string order of bit names.

## Comparison

Both streams must be non-empty and finish with `end`; anything else is a
harness failure. A gate's `through` stage covers every event whose stage (or
`at`, for a control event) is not past it in the gate files' stage order, in
every revision, attempt and trial. A control event located past that stage
ends its revision for the comparison, since what follows depends on work the
gate does not require; when it is a refusal or `unported` that ends the
stream, later revisions of the other stream are not compared either.

The covered events are compared in step: same stage, index and envelope, then
every other field, without `seq`, `note` and the fields `volatile.toml` names
as `stage.field.key`. Only those named fields are dropped; names chosen by a
specification, such as the keys of `values`, are always compared. The report
names the event, the first differing field with both values, the last
agreeing event and each side's note. With `--dump DIR` each probe is run again
with `--dump-seq N --dump-dir DIR/<entry>/<side>` and writes every diagram of
that event as `{"hash": HEX, "nodes": [[var, low, high], ...], "root": R}`,
where reference 1 is TRUE, node `k` of the list is reference `k + 2`, and a
negative reference is a complemented edge.

## Corpus and gate files

`corpus/<slice>.toml` holds `[[entry]]` tables:

```toml
[[entry]]
id = "tcommit-32"
kind = "source"                      # the model kind the entry ends in
revisions = [["TCommit.tla", "TCommit.cfg"]]
[entry.options]
type_invariant = "TCTypeOK"
[entry.files."TCommit.tla"]
from = "examples:transaction_commit/TCommit.tla"
[entry.files."TCommit.cfg"]
from = "examples:transaction_commit/TCommit.cfg"
replace = [["RM = {r1, r2, r3}", "RM = {r1, r2}"]]
```

A file comes from `examples:` (the pinned Examples `specifications`
directory), `recomp:` (the directory `fetch-recomp-inputs.sh` prints) or
`repo:`, with optional exact replacements that must each match once, or is
given inline as `text`.

`gates/<slice>.toml` may hold

- `order = [...]`: stage names in rank order (H1 declares the base list);
- `[[stage]]` with `name` and `after`, to insert a new stage;
- `[[gate]]` with `entries` (glob patterns over entry ids), optional `kinds`,
  `through` (the last stage that must agree) and `mode` (`port` by default;
  `self` gates apply to the oracle against itself);
- `[[mutation]]` with `name`, `entry`, `stage` and `index`, for `selftest`.

An entry that no gate of the chosen mode requires is still compared: it must
agree until one side emits `unported`, which ends it as partial agreement.

### The port's ratchet

In `port` mode every event the Rust probe emits must agree with the oracle's,
whatever the gates say, up to its `unported` event; a stream that is empty,
stops without `end`, or ends early without `unported` fails. An entry's gate
is the furthest `through` that any file in `gates/` gives it, and the gate is
exact: the furthest stage the entry agrees on must be that stage. Behind it,
the port regressed and the run fails. Ahead of it, the run fails until a gate
file says so, which is how progress is recorded.

So a slice that ports a stage moves its entries by adding its own file, and
leaves earlier files alone:

```toml
# gates/K1.toml
[[gate]]
entries = ["*"]
through = "constants"
```

When entries stop at different stages, the slice lists them by glob or `kinds`
in several `[[gate]]` tables; the report of an entry that is ahead names the
stage to write. Because the furthest gate wins, a later change cannot lower
an entry's gate without editing the file of the slice that raised it.
`--slice NAME` reads only that slice's gates and then checks only that the
entry is not behind them.

## Checker rows

`rowdiff.py` compares what the two checkers print, where the probe compares
how they got there. `rows/<slice>.toml` holds `[[row]]` tables:

```toml
[[row]]
id = "tcommit-nocommit"
entry = "tcommit-nocommit"          # the corpus entry whose files the check reads
argv = ["TCommit.tla", "TCommit.cfg", "--type-invariant", "TCTypeOK", "--trace", "t.json"]
artifacts = ["t.json"]              # JSON files the check writes, compared too
exit = 1                            # optional: what the Python checker must exit with
```

Each engine runs the row in its own copy of the entry's files. Their exit
codes, JSON rows and artifacts must be equal without the `[row]` fields of
`volatile.toml`. A difference the port keeps on purpose is declared in
`normalize/<slice>.toml` as a `[[rule]]` with `id`, `rows` (glob patterns over
row ids), `drop` (key patterns) and `reason`. A row the Rust checker answers
with `not ported to the Rust engine: ...`, and every row while there is no
Rust checker, is reported as not ported and does not fail.
