#!/bin/sh
# Photographs only our own overlay window in each state.
cd /Users/adarshagarwala/code/voice-live-lab/app
for d in listen work ask risk stop; do ./target/release/adaskive --demo $d 2>/dev/null & sleep 0.9; screencapture -x -o -l$(/private/tmp/claude-501/-Users-adarshagarwala-code-voice-live-lab/cf58e273-bfe1-4c3e-85b4-1d06c0f90180/scratchpad/wid) /private/tmp/claude-501/-Users-adarshagarwala-code-voice-live-lab/cf58e273-bfe1-4c3e-85b4-1d06c0f90180/scratchpad/o_$d.png; wait; done
python3 - <<P
from PIL import Image
ims=[Image.open(f"/private/tmp/claude-501/-Users-adarshagarwala-code-voice-live-lab/cf58e273-bfe1-4c3e-85b4-1d06c0f90180/scratchpad/o_{d}.png").convert("RGBA") for d in("listen","work","ask","risk","stop")]
w,h=ims[0].size; H=480; c=Image.new("RGBA",(w*3,H*2),(150,185,215,255))
for i,m in enumerate(ims): c.alpha_composite(m.crop((0,0,w,H)),(w*(i%3),H*(i//3)))
c.convert("RGB").resize((c.width//2,c.height//2)).save("/private/tmp/claude-501/-Users-adarshagarwala-code-voice-live-lab/cf58e273-bfe1-4c3e-85b4-1d06c0f90180/scratchpad/all.png")
P
