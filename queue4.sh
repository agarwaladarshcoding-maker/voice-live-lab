#!/bin/sh
# Latency, one after another: shared 65k tokens/min budget. Fresh session every 2 turns so old lists don't pile up.
until grep -q "QUEUE3 DONE" results/queue3.txt; do sleep 2; done
sleep 60
r(){ ./run.sh latency turns=2 "$@" || { sleep 65; ./run.sh latency turns=2 "$@"; }; }
for s in 11 12; do
 for n in 20 200; do
  r n=$n seed=$s
  r n=$n img=1 seed=$s
  r n=$n behavior=BLOCKING sched=NONE seed=$s
 done
 r n=200 skip=2 turns=1 seed=$s
 r n=20 via=realtime seed=$s
done
echo QUEUE4 DONE
