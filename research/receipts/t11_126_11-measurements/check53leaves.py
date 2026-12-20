import sys,time
from fractions import Fraction
sys.path.insert(0,'.bench/t11_126_10')
from lp import lp_feasible
# load sim51 definitions without running main
src=open('.bench/t11_126_11/sim51.py').read()
src=src.split("if __name__=='__main__':")[0]
exec(compile(src,'sim51.py','exec'))
# Need bounds as Fraction dict; Dfs eval state
base=list(rows)
def build_leaf(extra,pins):
    rs=list(base)+list(extra)
    B=prop(rs,pins) if pins else prop(rs,{})
    if B is None: return None,None
    seen=set()
    for terms,c0 in rs:
        if len(terms)==1:
            (a0,k0),=terms.items()
            if k0==1 and c0.denominator==1: seen.add((a0,int(-c0)))
    for a0 in sorted(B):
        d=B[a0]
        if 0 in d and 1 in d and d[0]==d[1]:
            v0=int(d[0])
            if (a0,v0) not in seen:
                rs.append(({a0:Fraction(1)},Fraction(-v0))); seen.add((a0,v0))
    return rs,B
def rref_sparse(n, rows):
    basis={}
    for d0,c0 in rows:
        d=dict(d0); c=c0
        while True:
            found=None; best=None
            for col in d:
                if col in basis:
                    sz=len(basis[col][0])
                    if best is None or sz<best: best=sz; found=col
            if found is None: break
            bd,bc=basis[found]
            coef=d.pop(found)
            for k,v in bd.items():
                nv=d.get(k,Fraction(0))-coef*v
                if nv==0: d.pop(k,None)
                else: d[k]=nv
            c=c-coef*bc
        if not d:
            if c!=0: return None,None
            continue
        unit=[col for col,v in d.items() if abs(v)==1]
        p=min(unit) if unit else min(d, key=lambda k: abs(d[k]))
        coef=d[p]
        d={k:v/coef for k,v in d.items() if k!=p}
        c=c/coef
        basis[p]=(d,c)
    free=[i for i in range(n) if i not in basis]
    memo={}
    def expand(x):
        if x in memo: return memo[x]
        if x not in basis: return ({x:Fraction(1)},Fraction(0))
        d,c=basis[x]; acc={}; const=-c
        for k,v in d.items():
            fk,ck=expand(k)
            for a,av in fk.items():
                nv=acc.get(a,Fraction(0))+(-v)*av
                if nv==0: acc.pop(a,None)
                else: acc[a]=nv
            const += (-v)*ck
        memo[x]=(acc,const); return memo[x]
    for p in basis:
        if p not in memo: expand(p)
    return free,memo
def check(rs,B,label):
    n=len(atoms)
    free,memo=rref_sparse(n,rs)
    if free is None: print(label,'ROW INCONSISTENT'); return
    fidx={a:i for i,a in enumerate(free)}
    expr={a:memo[a] for a in memo}
    for a in free: expr[a]=({a:Fraction(1)},Fraction(0))
    cons=[]
    for a,d in B.items():
        fs,const=expr[a]
        if 0 in d:
            lo=d[0]; cons.append(({fidx[k]:-v for k,v in fs.items() if v!=0},const-lo))
        if 1 in d:
            hi=d[1]; cons.append(({fidx[k]:v for k,v in fs.items() if v!=0},hi-const))
    nf=len(free); nc=len(cons); m=nf+1
    matrix=[[Fraction(0)]*nc for _ in range(m)]
    for j,(coeffs,rhs) in enumerate(cons):
        for fi,v in coeffs.items(): matrix[fi][j]=v
        matrix[nf][j]=rhs
    rhsvec=[Fraction(0)]*nf+[Fraction(-1)]
    z=lp_feasible(matrix,rhsvec,nc)
    print(label,'vars',n,'rows',len(rs),'nf',nf,'cons',nc,'feasible?',z is None,'cert?',z is not None)
# leaves from dfs53: a ids? dfs used split first bits from bad: split list 66,218,220,234...
# run a small DFS reproducing and check leaves
from collections import Counter
leaves=[]
def ev(extra,pins):
    rs,B=build_leaf(extra,pins)
    if B is None: return None
    free=set(free_set)-set(a for a in free_set if a in B and 0 in B[a] and 1 in B[a] and B[a][0]==B[a][1])
    cur,np,nr=unit_elim(target,rs,free)
    bad=[(a,k) for a,k in cur[0].items() if k.denominator==1 and int(k)%p!=0 and a not in pins]
    cb=cur[1].denominator==1 and int(cur[1])%p!=0
    return rs,B,cur,bad,cb
def dfs(extra,pins,depth):
    r=ev(extra,pins)
    if r is None: leaves.append(('contra',dict(pins),depth)); return
    rs,B,cur,bad,cb=r
    bad_atoms=[a for a,k in bad]
    bits=[a for a in bad_atoms if bounds.get(a,{}).get(0)==0 and bounds.get(a,{}).get(1)==1]
    if not bad:
        if not cb: leaves.append(('closed',dict(pins),depth)); return
        leaves.append(('constbad',dict(pins),depth)); check(rs,B,('leaf-constbad',pins)); return
    if not bits or depth>=6:
        leaves.append(('stuck',dict(pins),depth)); return
    a=bits[0]
    for v in (0,1):
        e=list(extra)+[({a:Fraction(1)},Fraction(-v))]
        pp=dict(pins); pp[a]=v
        dfs(e,pp,depth+1)
dfs([],{},0)
print('leaves',leaves)
