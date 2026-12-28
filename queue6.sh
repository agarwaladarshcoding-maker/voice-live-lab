#!/bin/sh
until grep -q "QUEUE5 DONE" results/queue5.txt; do sleep 2; done
sleep 40
r(){ ./run.sh work "$@" || { sleep 65; ./run.sh work "$@"; }; }
r sc=reply,popup,tworahuls how=turn,result
r sc=missing,crossapp,delete,change how=turn,result
r sc=reply,popup,tworahuls,missing,crossapp,delete,change how=turn,result
echo QUEUE6 DONE
