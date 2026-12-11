---- MODULE LetRandomReuse ----
EXTENDS Naturals, TLC
VARIABLE x

Init == x = 0
Next == LET s == RandomElement({1, 2}) IN x' = s + s
Inv == x # 3
====
