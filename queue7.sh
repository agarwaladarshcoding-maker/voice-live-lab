#!/bin/sh
until grep -q "QUEUE6 DONE" results/queue6.txt; do sleep 2; done
sleep 60
r(){ ./run.sh work how=turn "$@" || { sleep 65; ./run.sh work how=turn "$@"; }; }
for i in 1 2 3; do r sc=two_answer,missing_answer,missing_no,vague_answer; done
r sc=reply,crossapp,delete,change
echo QUEUE7 DONE
