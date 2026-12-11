---- MODULE SeenProp ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
\* The step from 1 (level 2) back to the seen state 0 violates Prop.
Next == x' = (x + 1) % 2
Prop == [][TLCGet("level") < 2]_x
====
