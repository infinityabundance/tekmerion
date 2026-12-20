import sys,time,math
from fractions import Fraction
sys.argv=['x','.bench/t11_126_11/run11_dump.txt']
src=open('.bench/t11_126_11/sim51.py').read(); exec(compile(src,'sim51.py','exec'))
# reconstruct initial forced state
forced_base={a:v for a,v in forced0}
rs_base=list(rows)
# add existing forced equalities if not in rows? dump rows likely include many; add all forced eq rows not duplicates? mimic kernel rows include forced rows already; skip adding base forced eq rows already in rows? We'll ensure all forced atoms in forced_acc rows for unit elim? They are not free except input; their values needed? residual matches with rows and free excluding forced inputs; dump matched earlier.
# For split assumptions and propagation fixed rows we add equality rows.
def eval_state(extra_rs, pins):
    rs=list(rs_base)+list(extra_rs)
    # propagate if pins (and maybe forced?) using bounds
    B=prop(rs,pins) if pins else prop(rs,{})
    if B is None: return ('contra',None,None,None)
    # add fixed atom rows from B (like fwd_forced_eqs) for all fixed atoms
    seen=set()
    for terms,c0 in rs:
        if len(terms)==1:
            (a0,k0),=terms.items()
            if k0==1 and c0.denominator==1: seen.add((a0,int(-c0)))
    added=0
    for a0 in sorted(B):
        d=B[a0]
        if 0 in d and 1 in d and d[0]==d[1]:
            v0=int(d[0])
            if (a0,v0) not in seen:
                rs.append(({a0:Fraction(1)},Fraction(-v0))); seen.add((a0,v0)); added+=1
    # free inputs minus forced fixed? only input limbs fixed by B
    fixed_inputs={a for a in free_set if a in B and 0 in B[a] and 1 in B[a] and B[a][0]==B[a][1]}
    # also any forced_base input limbs
    free=set(free_set)-fixed_inputs
    cur,np,nr=unit_elim(target,rs,free)
    bad=[(a,k) for a,k in cur[0].items() if k.denominator==1 and int(k)%p!=0 and a not in pins]
    cb=cur[1].denominator==1 and int(cur[1])%p!=0
    return ('ok',cur,bad,cb)
nodes=0; leaves=[]; maxdepth=0; t=time.time()
def dfs(extra,pins,depth,path):
    global nodes,maxdepth
    nodes+=1; maxdepth=max(maxdepth,depth)
    if nodes%100==0: print('nodes',nodes,'depth',depth,'time',round(time.time()-t,1),flush=True)
    if nodes>5000: return ('BUDGET',)
    res=eval_state(extra,pins)
    if res[0]=='contra': return ('contra',)
    _,cur,bad,cb=res
    bad_atoms=[a for a,k in bad]
    bits=[a for a in bad_atoms if bounds.get(a,{}).get(0)==0 and bounds.get(a,{}).get(1)==1]
    if not bad:
        if not cb: leaves.append(('closed',dict(pins),depth)); return ('closed',)
        leaves.append(('constbad',dict(pins),depth)); return ('constbad',)
    if not bits:
        leaves.append(('nobits',dict(pins),depth)); return ('nobits',)
    if depth>=6:
        leaves.append(('depth',dict(pins),depth)); return ('depth',)
    a=bits[0]
    outs=[]
    for v in (0,1):
        e=list(extra)+[({a:Fraction(1)},Fraction(-v))]
        pp=dict(pins); pp[a]=v
        outs.append(dfs(e,pp,depth+1,path+[(a,v)]))
    return tuple(outs)
r=dfs([],{},0,[])
print('result',r,'nodes',nodes,'maxdepth',maxdepth,'leaves',len(leaves),'time',round(time.time()-t,2))
from collections import Counter
print(Counter(l[0] for l in leaves))
for l in leaves[:20]: print(l[0],l[2],l[1])
