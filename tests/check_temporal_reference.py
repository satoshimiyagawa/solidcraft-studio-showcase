"""Independent temporal-delta model and manifest checks, not compiled Rust."""
import random, math, json
from pathlib import Path
rng=random.Random(1701)
checks=0
# Include gradual changes: compare with displayed frame, not last source frame.
for tol in (0,4,8):
 for table in (32,64,128,256):
  p=[tuple(rng.randrange(256) for _ in range(3)) for _ in range(table-1)]
  p[:16]=[(i*4,i*4,i*4) for i in range(16)]
  for w,h in ((1,1),(4,5),(32,18),(64,36)):
   displayed=None
   for t in range(48):
    cur=[(t//3+i)%16 if i%2==0 else rng.randrange(table-1) for i in range(w*h)]
    new=[a if displayed is not None and tol and max(abs(x-y) for x,y in zip(p[a],p[b]))<=tol else b for i,b in enumerate(cur) for a in [displayed[i] if displayed is not None else b]]
    assert all(max(abs(x-y) for x,y in zip(p[a],p[b]))<=tol for a,b in zip(new,cur))
    if displayed is None:assert new==cur;decoded=new.copy()
    else:
     delta=[table-1 if a==b else b for a,b in zip(displayed,new)]
     decoded=[a if b==table-1 else b for a,b in zip(displayed,delta)]
    assert decoded==new and max(decoded)<table-1
    displayed=decoded;checks+=1
# Check color curve closure, static colors, valid bounds.
colors=0
for n in range(4,49):
 for i in range(n+1):
  for j in range(3):
   t=(1-math.cos(math.tau*i/n+j*math.tau/3))/2
   for a,b in [((.35,.75,1),(1,.32,.65)),((1,.24,.58),(.18,.72,1)),((1,.62,.35),(.42,.72,1))]:
    c=[x+(y-x)*t for x,y in zip(a,b)];assert all(0<=v<=1 for v in c);colors+=1
root=Path(__file__).resolve().parents[1];m=json.loads((root/'studio-showcase/plugin.json').read_text(encoding='utf-8'));e={x['name']:x['input_schema']['properties'] for x in m['runtime']['entries']}
assert m['version']=='0.3.0'
assert len(e['render-showcase']['performance']['oneOf'])==6
assert {x['const'] for x in e['render-showcase']['lighting_color']['oneOf']}=={'neutral','warm','cool','neon_pulse','warm_cool','red_blue','purple_gold'}
assert e['render-showcase']['lighting_color']['default']=='neutral'
assert e['render-showcase']['frames']['maximum']==48
s=(root/'src/animation.rs').read_text(encoding='utf-8');assert 'previous=current' in s and 'hold_nearby(&previous,&mut current,p,tolerance)' in s
assert 'PREVIOUS_COLOR_VERSION: &str = "0.1.6"' in (root/'src/lib.rs').read_text(encoding='utf-8')
print(f'PASS: {checks} temporal error and delta reconstruction cases; {colors} color curve samples; manifest checks')
