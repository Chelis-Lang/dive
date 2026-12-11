---- MODULE ShortcutDeadlock ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 1
\* 2 and 3 are both first reached at level 2, so 4 is at level 3, where Next
\* is disabled. The longer path 1, 2, 3 reaches 3 at position 3 only.
Next == /\ TLCGet("level") < 3
        /\ \/ x < 4 /\ x' = x + 1
           \/ x = 1 /\ x' = 3
====
