# Scores results/exp1*.jsonl against scenarios.json. usage: score.py file [detail]
import json,re,sys,statistics as st
from collections import defaultdict
SC=json.load(open('scenarios.json'))
def key(s): return (s.get('do','')+' '+str(s.get('target',''))+' '+str(s.get('text',''))).lower()
def fits(e,s):
    t=(str(s.get('target',''))+' '+str(s.get('text',''))).lower()
    return re.fullmatch(e[0],s.get('do','')) and re.search(e[1],t)
def score(r):
    sc=SC[r['sc']]; ends=r['ends']; rel=[e['t'] for e in r['ev'] if e['k']=='release'][0]
    steps=[(e['t'],s) for e in r['ev'] if e['k']=='call' for s in (e['v']['args'] or {}).get('steps',[])]
    out=dict(want=0,got=0,dup=0,wrong=0,prem=0,early=0,undo=0,wait=0,lat=[],mid=0); used=set()
    for i,e in enumerate(sc['expect']):
        if not e: continue
        out['want']+=1; hit=[j for j,(t,s) in enumerate(steps) if fits(e,s) and j not in used]
        if hit:
            j=hit[0]; out['got']+=1; used.add(j); d=steps[j][0]-ends[i]; out['lat'].append((i,d,steps[j][0]-ends[-1]))
            out['early']+= d<0; out['mid']+= steps[j][0]<ends[-1]
            for k in hit[1:]: out['dup']+=1; used.add(k)
    for j,(t,s) in enumerate(steps):
        if j in used: continue
        if s.get('do')=='undo' and sc.get('premature'): out['undo']+=1
        elif any(re.fullmatch(p,key(s).strip()) for p in sc.get('premature',[])): out['prem']+=1
        else: out['wrong']+=1
    out['tok']=sum(e['v'].get('promptTokenCount',0) for e in r['ev'] if e['k']=='usageMetadata')
    out['wait']=sum(e['k']=='call' and e['v']['name']=='wait' for e in r['ev'])
    out['turns']=sum(e['k']=='usageMetadata' for e in r['ev'])
    out['spoke']=sum(e['v'] for e in r['ev'] if e['k']=='audio_out')
    out['steps']=[(round(t-ends[-1]),key(s).strip()) for t,s in steps]
    return out
def rng(x): return f"{st.median(x):.0f} ({min(x):.0f}..{max(x):.0f})" if x else '-'
if __name__=='__main__':
    G=defaultdict(list)
    for l in open(sys.argv[1]):
        r=json.loads(l)
        if 'error' in r: print('ERROR',r['mode'],r['sc'],r['error'][:200]); continue
        s=score(r); G[(r['mode'],r['gap'],r.get('tag','')+'-'+r.get('handling','')[:3])].append((r,s))
    for k in sorted(G):
        v=[s for _,s in G[k]]; S=lambda f:sum(x[f] for x in v)
        lat=[d for x in v for (_,d,_) in x['lat']]
        print(f"{'/'.join(k):22} runs={len(v)} right={S('got')}/{S('want')} midspeech={S('mid')} dup={S('dup')} wrong={S('wrong')} premature={S('prem')} undo={S('undo')} wait={S('wait')} beforePhraseEnd={S('early')} | after phrase end ms {rng(lat)} | turns/run {S('turns')/len(v):.1f} tok/run {S('tok')/len(v):.0f} spoke_ms {S('spoke')}")
        if len(sys.argv)>2:
            for r,x in G[k]: print('     ',r['voice'][:3],r['sc'],[round(e-r['ends'][-1]) for e in r['ends']],x['steps'])
