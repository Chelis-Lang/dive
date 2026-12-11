---- MODULE SeenInitProp ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x \in {0, 1}
\* The first step, into the initial state 1, violates Prop.
Next == x' = 1
Prop == [][TLCGet("level") > 5]_x
====
