"""Independent palette/delta, ordering and color-loop reference checks; not compiled Rust."""
import math, random, json
from pathlib import Path
rng=random.Random(106)
checks=0
for table in (32,64,128,256):
    transparent=table-1
    for w,h in [(1,1),(5,9),(32,18),(64,36)]:
        prev=None
        for f in range(48):
            cur=bytearray(prev or bytes(w*h))
            for _ in range((0,1,5,w*h)[f%4]):cur[rng.randrange(w*h)]=rng.randrange(transparent)
            if prev is None:rect=(0,0,w,h)
            else:
                changed=[i for i in range(w*h) if prev[i]!=cur[i]]
                if changed:
                    xs=[i%w for i in changed];ys=[i//w for i in changed];rect=(min(xs),min(ys),max(xs)+1,max(ys)+1)
                else:rect=(0,0,1,1)
            out=bytearray(prev or bytes(w*h));x0,y0,x1,y1=rect
            for y in range(y0,y1):
                for x in range(x0,x1):
                    i=y*w+x;idx=transparent if prev is not None and cur[i]==prev[i] else cur[i]
                    if idx!=transparent:out[i]=idx
            assert out==cur and max(cur)<transparent
            prev=cur;checks+=1
color_checks=0
for n in range(4,49):
 for a,b in [((.35,.75,1),(1,.32,.65)),((1,.24,.58),(.18,.72,1)),((1,.62,.35),(.42,.72,1))]:
  for j in range(3):
   def color(i):
    t=(1-math.cos(math.tau*i/n+j*math.tau/3))/2
    return tuple(x+(y-x)*t for x,y in zip(a,b))
   assert max(abs(x-y) for x,y in zip(color(0),color(n)))<1e-12
   for i in range(n):assert all(0<=v<=1 for v in color(i));color_checks+=1
root=Path(__file__).resolve().parents[1];m=json.loads((root/'studio-showcase/plugin.json').read_text(encoding='utf-8'));e={v['name']:v['input_schema']['properties'] for v in m['runtime']['entries']}
for name in ['render-showcase']:
 assert {x['const'] for x in e[name]['gif_priority']['oneOf']}=={'balanced','resolution','color','compact'}
 assert e[name]['gif_priority']['default']=='balanced'
assert {x['const'] for x in e['render-showcase']['lighting_color']['oneOf']} >= {'neon_pulse','warm_cool'}
s=(root/'src/animation.rs').read_text(encoding='utf-8');assert '"resolution"=>&[256,128,64,32]' in s and '"balanced"=>&[256,128]' in s and 'Some(transparent)' in s
assert 'for i in 0..n' in s
print(f'PASS: {checks} variable-table delta cases, {color_checks} color samples, policy/schema checks')
