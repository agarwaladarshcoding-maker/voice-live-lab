#!/bin/sh
# Sequential on purpose: every session shares one 65k tokens/min budget.
P="./run.sh speech handling=interrupt out=results/exp1_main.jsonl tag=v3"
r(){ $P "$@" || { sleep 65; $P "$@"; }; }
ALL=gmail,notes,youtube,slack,correct,reverse,draft
r sc=gmail,slack,correct,reverse mode=single,auto:200,piece:1000
r sc=gmail,slack,correct,reverse mode=piece:600,piece:1500,holdpiece:1000
r sc=$ALL mode=hold:200 voice=Samantha,Rishi
r sc=$ALL mode=hold:100 voice=Samantha gap=80
r sc=$ALL mode=hold:200 voice=Rishi,Samantha
r sc=gmail,slack,correct,reverse mode=holdpiece:1000,holdpiece:1500 gap=80
echo QUEUE1 DONE
