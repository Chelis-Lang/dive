---- MODULE BigRange ----
\* An interval whose ends are outside the core's inline 61-bit range.
EXTENDS Integers
VARIABLE x
Init == x \in (2^62)..(2^62 + 2)
Next == UNCHANGED x
====
