#!/bin/sh
until grep -q "QUEUE7 DONE" results/queue7.txt; do sleep 2; done
sleep 60
r(){ ./run.sh work how=turn matches=1 "$@" || { sleep 65; ./run.sh work how=turn matches=1 "$@"; }; }
for i in 1 2 3 4; do r sc=tworahuls,two_answer; done
for i in 1 2; do r sc=reply,popup,crossapp,delete,missing_answer,vague_answer; done
echo QUEUE8 DONE
