---- MODULE ReplayTiny ----
EXTENDS Naturals, FiniteSets, TLC
CONSTANT Proc
VARIABLES state, done
TypeInvariant == state \in [Proc -> {"idle", "busy", "done"}] /\ done \subseteq Proc
Init == state = [p \in Proc |-> "idle"] /\ done = {}
Start(p) == state[p] = "idle" /\ state' = [state EXCEPT ![p] = "busy"] /\ UNCHANGED done
Finish(p) == state[p] = "busy" /\ state' = [state EXCEPT ![p] = "done"] /\ done' = done \cup {p}
Next == \E p \in Proc : Start(p) \/ Finish(p)
Bound == Cardinality(done) < 2
NeverDone == done = {}
Sym == Permutations(Proc)
====
