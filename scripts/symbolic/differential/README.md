# Symbolic probe protocol

The Rust port of the symbolic engine is checked against the Python engine one
pipeline checkpoint at a time. A *probe* runs one request and prints one JSON
object per checkpoint; `compare.py` walks two such streams and stops at the
first event that differs. This file is the whole contract: a second emitter
can be written from it without reading `probe.py`.

```
scripts/symbolic/differential/
  probe.py        the Python engine's emitter
  compare.py      run, diff, selftest, list
  volatile.toml   row fields that are never compared
  corpus/*.toml   corpus entries, one file per slice
  gates/*.toml    stage order, required agreement and planted mutations, one file per slice
```

A slice adds `corpus/<slice>.toml` and `gates/<slice>.toml`. The tools read
every file in both directories, so a slice does not edit another slice's file
or the tools.

## Running

```sh
py=target/symbolic-python/bin/python
$py scripts/symbolic/differential/compare.py selftest
$py scripts/symbolic/differential/compare.py run --right "$rust_probe"
$py scripts/symbolic/differential/compare.py run --slice H3 --entry kvs-small --dump target/probe-dump
$py scripts/symbolic/differential/compare.py diff left.jsonl right.jsonl --through witness
```

`run` builds each corpus entry in a work directory, exports its revisions with
`symbolic_input`, runs the `--left` and `--right` commands (both default to
`probe.py`) with the request path appended and that directory as the working
directory, and compares their standard output. Leading `NAME=VALUE` words of a
command set its environment. The exit status is 0 for agreement, 1 for a
divergence and 2 when a probe or the harness failed. `selftest` runs
`probe.py` against itself under two hash seeds over the whole corpus, then
each `[[mutation]]` of the gate files, and requires every mutation to be
reported at its declared event.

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
the reachability driver (which starts with the bit-level source model and
falls back as the engine does), `property` the property proof, `path` the
symbolic path check and `induction` the named-induction check.

## Stream

UTF-8 JSON Lines on standard output, one event per line, in the order the
engine reaches the checkpoints. Every event has the envelope

| field | type | meaning |
| --- | --- | --- |
| `seq` | integer | position in the stream from 0; never compared |
| `stage` | string | the checkpoint |
| `index` | integer | position within a repeated stage; absent on single events |
| `entry` | string | the request's `entry` |
| `kind` | string | the model class bound at this point: `source`, `permuted`, `property`, `induction`, `path` or `whole` |
| `revision` | integer | index into `revisions` |
| `attempt` | integer | refinement worker request within the revision, from 0; 0 without refinement |
| `trial` | integer | inferred-layout trial of a property proof, from 0; 0 elsewhere |

followed by the stage's fields. A `note` field may be present on any event. It
is diagnostic provenance, shown in a divergence report and never compared.
`compare.py` compares everything else structurally, so a new stage or field
needs no comparator change, only a line in a gate file.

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
- **A finite value key** is the Python `repr` of the engine's value: a model
  value is a string (`'p1'`), and other values are tagged tuples such as
  `('int', 3)`, `('string', 'idle')`, `('padding', 3)`,
  `('record', (('body', ('string', 'v')), ('key', ('int', 0))))` and
  `('tuple', (...))`. `repr` writes strings in single quotes (double quotes
  when the text contains `'` and no `"`), a one-element tuple as `(x,)`, and
  booleans as `True` and `False`.
- **An engine value** is one of
  `{"bdd": F}`,
  `{"atom": [[key, F], ...]}` (a scalar: one guard per alternative),
  `{"members": [[key, F], ...], "enumeration": NAME}` (a set: one membership
  condition per element, in the engine's element order),
  `{"function": [[key, value], ...]}`,
  `{"function_space": [domain, codomain]}`, `{"powerset": domain}` or
  `{"integer_update": [relative, value]}`.
- **A bit map** (`change`, `update`, `rename` of a permutation) is a list of
  `[bit name, F]` pairs sorted by the bit name as a string, so `b10` sorts
  before `b2`.

### Stages

In pipeline order. *Batch* stages are emitted together once the step that
produces them has finished, so a refusal inside that step leaves none of them
in the stream.

| stage | fields |
| --- | --- |
| `input` | `sha256` and `bytes` of the document, `options` of the request. Emitted each time the engine reads the document: once per revision, and again for each refinement attempt |
| `constants` | `constants`: engine values of the configured constants in document order; `overrides`: `[definition index, value]` pairs |
| `assume[i]` | `name`, `value` of each `ASSUME` in document order |
| `spec` | `name`: the checked `SPECIFICATION`, or null |
| `layout.types` | `types`: `[variable, engine value]` in declaration order; `atoms`: the permuted model values; `whole_domains`: `[path keys, engine value]` of refined set domains |
| `layout.leaves[i]` (batch) | one per layout field in allocation order: `path` (keys from the variable name inward), `bits` (names in field order), `choices` (keys of a scalar's alternatives including padding, or null for a membership bit), `group` (cluster index or -1), `role` (symmetry lane or -1). The note carries the engine's sort key |
| `whole.alphabets[i]` | kind `whole` only, in place of the two layout stages: `variable`, `bits`, `values` (each value as nested `[tag, payload]` lists in alphabet order) |
| `variables[i]` (batch) | one per state bit in allocation order: `name`, `level`, `next_level` (levels of the bit and its primed copy), `group`, `role` (`[lane, slot]` or null) |
| `init` | `initial`, `generated` (initial witnesses before deduplication), `missing` (keys of refined members Init needs). Kind `whole` has `initial` only |
| `constraint` | `constraint`: the conjunction of the configured constraints |
| `property[i]` (batch) | `name`, `predicate`, in the order the engine checks them |
| `witness[i]` | one per enumerated action witness of `Next`, in enumeration order: `guard`, `assigned` (variables assigned, in assignment order), `change` (bit map of the bits whose next value is not the bit itself). The note names the expression path, operators and binder values |
| `effects[i]` (batch) | the merged action list: `guard`, `update` (bit map). Witnesses with equal updates are merged in first-seen order |
| `partitions[i]` (batch) | one per distinct update, in first-seen order: `effects` (indices into `effects`), `parts`: `[{"relation": F, "quantify": [bits], "rename": [[primed, bit], ...]}]` in image order. Not emitted for kind `induction` |
| `permutations[i]` (batch) | kind `permuted`: `permutation` (image of each atom index), `rename` (bit map) |
| `whole.checks` | kind `whole`: `checks`: `[name, F]` successor obligations |
| `support` | kind `property`: `bits` in the property's cone of influence, by level |
| `certify[k]` | kind `property`: `candidate`, `checked` (obligations reused), `failed` (obligation name or null), `obligations` (count or null) |
| `sweep[n]` | kind `property`: `reached`: the states closure sweep `n` checks |
| `layer[d]` (batch) | `frontier` and `reached` at depth `d`, initial states at 0. On a violation the layers end at the violating one. Kind `path` emits `frontier` only, as each exact-depth layer is computed |
| `closure` | refinement: `reached`, `depth` of the admitted closure |
| `induction[d]` | kind `path`: `frontier` of each step of the k-induction chain |
| `result` | `row`: the engine's report row without its `trace` |
| `trace[i]` | `values` of each witness state, as in the row's `dive-trace` |
| `end` | `exit`: the driver's status (0 success, 1 violation, 2 unsupported or inconclusive, 3 error, 4 stopped). Always the last event |

A session repeats the sequence from `input` for each revision. A revision that
reuses its predecessor's work still emits its bind stages and then whatever
search stages it actually ran.

### Control events

These carry `at`, the stage that was in progress, which is the stage whose
event would have come next.

| stage | fields | meaning |
| --- | --- | --- |
| `retry` | `cause`, `at`, then `reason` and `class`, or `escapes` | another model takes over. Causes: `value-permutation` (the permuted model replaces the source model), `whole-values` (the whole-value model does), `changed-relation` and `restart` (the refinement worker starts again), `layout-growth` (the next property trial; `escapes` is `[variable, [keys]]`) |
| `grow` | `at`, `members` (sorted keys of `(path, member)` pairs) | a refinement attempt begins with these members added |
| `refusal` | `at`, `verdict` (`unsupported`, `stopped`, `error`, `inconclusive`), `reason`, `class`, optional `row` | the driver gave up; `end` follows |
| `unported` | `at`, optional `feature` | an emitter that does not implement the next stage stops here |

`retry` and `grow` are emitted in the envelope of the attempt they begin.
`class` is `named` when the engine words the reason itself and `accidental`
when the text is a Python exception's. An accidental refusal is compared by
`at` and `verdict` only.

## Comparison

Both streams are cut before their first event whose stage (or `at`, for a
control event) is past the entry's required stage, then compared event by
event: same stage, index and envelope, then every other field, with `seq`,
`note` and the patterns of `volatile.toml` dropped at any depth. The report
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

- `order = [...]`: stage names in pipeline order (H1 declares the base list);
- `[[stage]]` with `name` and `after`, to insert a new stage;
- `[[gate]]` with `entries` (glob patterns over entry ids), optional `kinds`,
  `through` (the last stage that must agree) and `mode` (`port` by default;
  `self` gates apply to the oracle against itself);
- `[[mutation]]` with `name`, `entry`, `stage` and `index`, for `selftest`.

An entry that no gate of the chosen mode requires is still compared: it must
agree until one side emits `unported`, which ends it as partial agreement.
