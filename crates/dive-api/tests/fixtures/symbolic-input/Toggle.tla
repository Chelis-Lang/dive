---- MODULE Toggle ----
CONSTANTS Procs, Start
ASSUME StartIsBoolean == Start \in BOOLEAN
ASSUME Procs # {}
VARIABLES on, owner
vars == <<on, owner>>
Flip == TRUE
Init == on = Start /\ owner \in Procs
Next == \/ ~on /\ on' = Flip /\ UNCHANGED owner
        \/ on /\ on' = FALSE /\ owner' \in Procs
Spec == Init /\ [][Next]_vars
TypeOK == on \in BOOLEAN /\ owner \in Procs
Off == ~on
Sym == {f \in [Procs -> Procs] : \A a, b \in Procs : a # b => f[a] # f[b]}
Handover == [][owner' = owner \/ on]_vars
====
