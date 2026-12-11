---- MODULE BigCounter ----
EXTENDS Integers
VARIABLE x, y
Init == x = 9007199254740991 /\ y = 0 - 9223372036854775807
Next == x' = x + 1 /\ y' = y - 1
Small == x < 9007199254740993
====
