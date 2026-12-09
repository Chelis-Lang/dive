---- MODULE QuantifiedFairNext ----
EXTENDS Naturals
VARIABLES x, pc

\* PlusCal's fairness shape. TLC evaluates no fairness part before Next and
\* reports the Next error (2179).
vars == <<x, pc>>
Procs == {1, 2}
Init == x = 0 /\ pc = [p \in Procs |-> "a"]
Step(p) == pc[p] = "a" /\ x' = p \div x /\ pc' = [pc EXCEPT ![p] = "b"]
Next == \E p \in Procs : Step(p)
Spec == Init /\ [][Next]_vars /\ \A p \in Procs : WF_vars(Step(p))
Live == <>(x = 5)
====
