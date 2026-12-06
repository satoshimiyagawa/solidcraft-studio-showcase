"""Independent reference composition test (not a Rust codec integration test)."""
import random
from pathlib import Path
import json

def rect(prev, cur, w, h, c):
    if len(prev)!=len(cur):return 0,0,w,h
    changed=[i for i in range(w*h) if prev[i*c:(i+1)*c]!=cur[i*c:(i+1)*c]]
    if not changed:return 0,0,1,1
    xs=[i%w for i in changed];ys=[i//w for i in changed]
    return min(xs),min(ys),max(xs)-min(xs)+1,max(ys)-min(ys)+1

def reconstruct(prev,cur,w,h,c):
    x,y,rw,rh=rect(prev,cur,w,h,c)
    out=bytearray(prev if len(prev)==len(cur) else bytes(len(cur)))
    for yy in range(y,y+rh):
        for xx in range(x,x+rw):
            i=(yy*w+xx)*c
            if c==1 and len(prev)==len(cur) and prev[i]==cur[i]:
                # reserved GIF transparent index: leave displayed pixel unchanged
                continue
            out[i:i+c]=cur[i:i+c]
    assert out==cur
    return rw*rh

def main():
    rng=random.Random(712);n=0
    for c in [1,3]:
        for w,h in [(1,1),(2,3),(5,9),(32,18),(64,36),(128,72)]:
            prev=b''
            for i in range(60):
                cur=bytearray(prev or bytes(w*h*c))
                for _ in range([0,1,5,20,w*h][i%5]):
                    j=rng.randrange(w*h)*c
                    cur[j:j+c]=bytes(rng.randrange(255 if c==1 else 256) for _ in range(c))
                reconstruct(prev,cur,w,h,c);prev=bytes(cur);n+=1
    # Frame zero resets the entire image even after a previous loop.
    assert rect(b'',bytes(100),10,10,1)==(0,0,10,10)
    # A no-change frame still gets a nonzero region for its playback delay.
    assert rect(bytes(100),bytes(100),10,10,1)==(0,0,1,1)
    m=json.loads((Path(__file__).parent.parent/'studio-showcase/plugin.json').read_text(encoding='utf-8'))
    assert m['version']=='0.3.0'
    e=next(e for e in m['runtime']['entries'] if e['name']=='render-showcase')
    assert e['input_schema']['properties']['frames']['maximum']==48
    assert e['input_schema']['properties']['frames']['default']==24
    print(f'PASS: {n} independent exact rectangle / composition cases; manifest frame limits preserved')
if __name__=='__main__':main()
