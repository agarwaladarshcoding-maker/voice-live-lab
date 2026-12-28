#!/bin/sh
# Sequential on purpose: shared 65k tokens/min budget.
r(){ ./run.sh latency "$@"; echo; }
r n=20 seed=1
r n=20 img=1 seed=2
r n=20 behavior=BLOCKING sched=NONE seed=3
r n=200 turns=4 seed=4
r n=200 img=1 turns=4 seed=5
r n=200 behavior=BLOCKING sched=NONE turns=4 seed=6
r n=20 via=realtime seed=7
r n=20 seed=8
r n=200 turns=4 seed=9
echo QUEUE2 DONE
