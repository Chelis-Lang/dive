---- MODULE WholeControl ----
EXTENDS ControlInputs
VARIABLE item
TypeInvariant == item \in [members: SUBSET {"a","b","c"}, stage: {"set","empty"}]
Init == /\ TypeInvariant
        /\ item = [members |-> {}, stage |-> "empty"]
Next == /\ item.stage = "empty"
        /\ item' = [members |-> StepValue, stage |-> "set"]
Bounded == item.members # {"a", "b", "c"}
====
