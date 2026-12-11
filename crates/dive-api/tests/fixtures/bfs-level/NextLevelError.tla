---- MODULE NextLevelError ----
EXTENDS Naturals, TLC
CONSTANT L
VARIABLE x
Init == x = 0
\* Next divides by zero when it expands 2 at level L. Search first reaches 2
\* at level 2, so only L = 2 has the error; the path 0, 1, 2 reaches 2 at
\* position 3.
Next == IF x = 2 THEN 1 \div (TLCGet("level") - L) = 0 /\ x' = x
        ELSE x' = (x + 1) % 3 \/ x' = 2
====
