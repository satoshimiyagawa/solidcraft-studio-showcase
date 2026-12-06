"""Independent geometry/pose checks for new v0.1.7 recipes, not compiled Rust."""
import math,json
from pathlib import Path
root=Path(__file__).resolve().parents[1]
count=0
for n in range(4,49):
 for pitch in (5,20,60,75):
  for sign in (-1,1):
   for i in range(n+1):
    phase=math.tau*i/n
    tilt=min(75,pitch+15*(1-math.cos(phase))/2)
    swing=sign*45*math.sin(phase)
    assert pitch-1e-10<=tilt<=75 and abs(swing)<=45+1e-10
    if i in (0,n):assert abs(tilt-pitch)<1e-10 and abs(swing)<1e-10
    count+=1
# Six top strips, twelve long side walls, twelve transverse step walls, floor.
for sx,sy,sz in [(0.001,0.001,0.001),(80,50,22),(100,100,30),(0,1,100),(100000,100000,100000)]:
 for frames in (1,48):
  extent=max(sx,sy,sz); side=max(.56*(max(sx,sy) if frames==1 else math.hypot(sx,sy)),.17*extent,.001)
  r=max(side*1.18,math.hypot(sx,sy)*.65,.002);dy=r/3; widths=[r*x for x in (.58,.87,.99,.99,.87,.58)]
  assert 18+2*sum(abs(b-a)/2>=1e-4 for a,b in zip([0]+widths,widths+[0]))+1<=32
  assert min(widths)>=1e-4 and dy/2>=1e-4
  for h_ratio in (.025,.065,.16):assert max(extent*h_ratio,.001)/2>=1e-4
  for i in range(720):
   a=math.tau*i/720;rad=math.hypot(sx,sy)/2;x=rad*math.cos(a);y=rad*math.sin(a)
   j=max(0,min(5,int((y+r)/dy)))
   assert abs(y)<=r and abs(x)<=widths[j]+1e-9
m=json.loads((root/'studio-showcase/plugin.json').read_text(encoding='utf-8'));e={x['name']:x['input_schema']['properties'] for x in m['runtime']['entries']}
assert m['version']=='0.3.0' and len(e['render-showcase']['performance']['oneOf'])==6
assert len(e['render-showcase']['stage']['oneOf'])==6 and e['render-showcase']['frames']['maximum']==48
assert 'PREVIOUS_HIGH_FRAME_VERSION' in (root/'src/lib.rs').read_text(encoding='utf-8')
print(f'PASS: {count} pose samples, 7200 footprint samples, stage panel bounds and manifest')
