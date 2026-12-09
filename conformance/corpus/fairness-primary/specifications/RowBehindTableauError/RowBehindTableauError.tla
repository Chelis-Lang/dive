---- MODULE RowBehindTableauError ----
EXTENDS Naturals
VARIABLES s, x

\* Live's state predicate fails on the only initial state. TLC evaluates it
\* before Next and reports GENERAL 1000; neither the Next error nor the
\* fairness row's CHOOSE error is reached.
Init == s = 0 /\ x = 0
Pick == s' = 1 /\ x' = CHOOSE v \in {1, 2} : v > 5
Next == s' = 1 /\ x' = 1 \div (x - x)
Spec == Init /\ [][Next]_<<s, x>> /\ WF_<<s, x>>(Pick)
Live == <>(1 \div x = 1)
====
