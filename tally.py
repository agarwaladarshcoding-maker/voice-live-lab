import json,statistics as st
from collections import defaultdict
G=defaultdict(list)
for l in open('results/work.jsonl'):
    r=json.loads(l); G[(('app check' if r.get('matches') else 'prompt v2') if 'asked' in r else 'prompt v1', r['how'], r['sc'])].append(r)
for k in sorted(G):
    v=G[k]; print(*k,f"{sum(r['ok'] for r in v)}/{len(v)}",'ends',[r['end'] for r in v],'asked',[r.get('asked') for r in v],'s',[round(r['total_ms']/1000,1) for r in v],'rounds',[r['rounds'] for r in v],'tok',[r['tok'] for r in v])
f=[r['first_ms'] for v in G.values() for r in v if r['first_ms']]; print('first decision ms',len(f),st.median(f),min(f),max(f))
gaps=[]
for v in G.values():
    for r in v:
        t=None
        for e in r['ev']:
            if e['k']=='sent': t=e['t']
            elif e['k']=='call' and t and r['how']=='turn': gaps.append(e['t']-t); t=None
gaps.sort(); print('decision ms (turn)',len(gaps),'med',st.median(gaps),'p90',gaps[int(.9*len(gaps))],'max',gaps[-1])
