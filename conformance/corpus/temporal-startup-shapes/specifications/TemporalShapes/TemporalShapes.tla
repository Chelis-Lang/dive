---- MODULE TemporalShapes ----
(* Smallest controls for the temporal formula shapes TLC classifies at
   start-up (#1484). Under Spec, x alternates between 0 and 1 forever. *)
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = 1 - x
Spec == Init /\ [][Next]_x /\ WF_x(Next)

AE0 == []<>(x = 0)
AE1 == []<>(x = 1)
EA0 == <>[](x = 0)

\* <=> with a temporal operand in each position.
IffTemporalHolds == AE0 <=> AE1
IffTemporalFails == AE0 <=> EA0
IffStateLeftHolds == (x = 0) <=> AE0
IffStateRightFails == AE0 <=> (x = 1)

\* => with a temporal operand in each position.
ImpliesTemporalHolds == AE0 => AE1
ImpliesTemporalFails == AE0 => EA0
ImpliesStateLeftHolds == (x = 0) => AE1
ImpliesStateRightFails == AE0 => (x = 1)

\* ~ of a temporal formula.
NotTemporalHolds == ~EA0
NotTemporalFails == ~AE0
NotNotTemporalHolds == ~~AE0

\* <> and [] applied to an action.
EventuallyActionHolds == <><<Next>>_x
EventuallyActionFails == <><<x' = 2>>_x
AlwaysActionHolds == [][Next]_x
AlwaysActionFails == [][x' = 1]_x

\* The fairness-like forms.
AlwaysEventuallyActionHolds == []<><<Next>>_x
AlwaysEventuallyActionFails == []<><<x' = 2>>_x
EventuallyAlwaysActionHolds == <>[][Next]_x
EventuallyAlwaysActionFails == <>[][x' = 1]_x
====
