#!/bin/sh
until grep -q "QUEUE4 DONE" results/queue4.txt; do sleep 2; done
sleep 60
P="./run.sh speech handling=interrupt out=results/exp1_follow.jsonl tag=v3 gap=80 mode=hold:60 sc=gmail,notes,youtube,slack,correct,reverse,draft"
for v in Samantha Rishi; do $P voice=$v || { sleep 65; $P voice=$v; }; done
echo QUEUE5 DONE
