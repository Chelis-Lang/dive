---- MODULE PrDup ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == \/ x = 0 /\ x' \in {1, 2}
        \/ x \in {1, 2} /\ x' = 3
        \/ x = 3 /\ UNCHANGED x
\* 3 is reached inside the model from 1 and outside it from 2. TLC checks
\* (and prints) the invariant on both, so <<"inv", 3>> prints twice.
AC == ~(x = 2 /\ x' = 3)
Inv == PrintT(<<"inv", x>>)
====
