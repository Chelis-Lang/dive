---- MODULE EnumerationCapAssume ----
\* An ASSUME whose filter must enumerate 121^5 functions, more than dive
\* enumerates (#1684). TLC streams the set; dive refuses by name.
EXTENDS Naturals
VARIABLE x
Break == {B \in [1..5 -> 1..121] : B[1] = 1}
ASSUME {B \in Break : FALSE} = {}
Init == x = 0
Next == UNCHANGED x
====
