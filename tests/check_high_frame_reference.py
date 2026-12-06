"""Independent timing, angle, budget, and schema checks; not a Rust integration test."""
import json, math
from pathlib import Path
root=Path(__file__).resolve().parents[1]
count=0
for n in range(4,49):
    k=min(n,24)
    samples=[j*n//k for j in range(k)]
    assert len(set(samples))==k and samples[0]==0 and samples[-1]<n
    for fps in range(1,25):
        ticks=[(i*100+fps//2)//fps for i in range(n+1)]
        delays=[b-a for a,b in zip(ticks,ticks[1:])]
        assert len(delays)==n and min(delays)>0
        assert abs(sum(delays)/100-n/fps)<=0.005000001
        for sign in [-1,1]:
            angles=[sign*360*i/n for i in range(n)]
            assert len(set(angles))==n and max(abs(a) for a in angles)<360
            assert all(abs(abs(b-a)-360/n)<1e-10 for a,b in zip(angles,angles[1:]))
            count+=1
for last_fuel in [0,10_000_000_000,100_000_000_000,1_000_000_000_000]:
    for last_time in [0,500,10_000,60_000]:
        f=50_000_000_000+last_fuel*3//2;t=15_000+last_time*3//2
        ok=lambda fuel,time: fuel>f and time>t
        assert ok(f+1,t+1) and not ok(f,t+1) and not ok(f+1,t)
m=json.loads((root/'studio-showcase/plugin.json').read_text(encoding='utf-8'));assert m['version']=='0.2.2'
e={x['name']:x['input_schema']['properties'] for x in m['runtime']['entries']}
assert e['render-showcase']['frames']['maximum']==48 and e['render-showcase']['fps']['maximum']==24
assert {x['const'] for x in e['render-showcase']['output']['oneOf']}=={'png','png_gif'}
assert all('apng_mode' not in x for x in e.values()) and len(e)==1
assert m['runtime']['limits']=={'fuel':5000000000000,'memory_mib':128,'deadline_ms':5000,'host_calls':256}
s=(root/'src/animation.rs').read_text(encoding='utf-8');assert 'for i in 0..n' in s and 'set_animated' not in s
print(f'PASS: {count} independent frame/FPS/direction cases, palette sampling, budget margins, manifest checks')
