---- MODULE LastFrontier ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
\* TLC finds the violation on 3, from 1, before it expands 2, whose Next
\* fails. Proving the level of 3 must not expand the rest of level 2.
Next == IF x = 0 THEN x' \in {1, 2}
        ELSE IF x = 1 THEN x' = 3
        ELSE x' = 1 \div 0
Inv == TLCGet("level") < 3
====
