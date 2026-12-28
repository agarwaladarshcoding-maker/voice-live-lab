#!/bin/sh
# Waits for queue2, then runs one after another: shared 65k tokens/min budget.
until grep -q "QUEUE2 DONE" results/queue2.txt; do sleep 2; done
P="./run.sh speech handling=interrupt out=results/exp1_follow.jsonl tag=v3"
r(){ $P "$@" || { sleep 65; $P "$@"; }; }
r sc=gmail,notes,youtube,slack,correct,reverse,draft mode=hold:60 gap=80
r sc=gmail,notes,youtube,slack mode=hold:120
r sc=gmail,slack,youtube mode=single,hold:200 sched=WHEN_IDLE tag=idle
r sc=gmail,notes,youtube,slack,correct,reverse,draft mode=auto:200 voice=Rishi
echo QUEUE3 DONE
