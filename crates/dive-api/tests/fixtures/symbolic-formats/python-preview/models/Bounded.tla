---- MODULE Bounded ----
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x + 1
InDomain == x < 2
Nonnegative == x >= 0
====
