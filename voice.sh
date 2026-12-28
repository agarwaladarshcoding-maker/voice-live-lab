#!/bin/sh
# usage: voice.sh out.pcm voice "words" ; [[slnc 350]] makes a pause
d=$(mktemp -d); say -v "$2" -o $d/a.aiff "$3" && afconvert -f WAVE -d LEI16@16000 -c 1 $d/a.aiff $d/a.wav && python3 -c "
import sys,random
b=open('$d/a.wav','rb').read(); p=b.find(b'data')+8; import array
a=array.array('h',b[p:p+(len(b)-p)//2*2]); a=array.array('h',[0]*4800)+a+array.array('h',[0]*1600)
for i in range(len(a)): a[i]=max(-32768,min(32767,a[i]+random.randint(-30,30)))
open('$1','wb').write(a.tobytes()); print(round(len(a)/16000,2),'s of speech')"
