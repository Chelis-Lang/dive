---- MODULE LevelDeadlock ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 1
Next == x < 3 /\ TLCGet("level") < 2 /\ x' = x + 1
====
