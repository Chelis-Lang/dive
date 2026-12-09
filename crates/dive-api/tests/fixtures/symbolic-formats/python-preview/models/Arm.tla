---- MODULE Arm ----
CONSTANT Id
VARIABLE st
Bounds == st \in [Id -> {"a","b","c"}]
Start == st = [i \in Id |-> "a"]
First(i) == /\ st[i] = "a" /\ (\A j \in Id : st[j] = "a")
            /\ st' = [st EXCEPT ![i] = "b"]
Last(i) == /\ st[i] = "b" /\ st' = [st EXCEPT ![i] = "c"]
Step == \E i \in Id : First(i) \/ Last(i)
Safe == ~((\E i \in Id : st[i] = "b") /\ (\E j \in Id : st[j] = "c"))
====
