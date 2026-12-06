"""Independent reference check for the manifest's conditional UI, not host execution."""
import json
from pathlib import Path
from itertools import product
root = Path(__file__).resolve().parents[1]
m = json.loads((root/'studio-showcase/plugin.json').read_text(encoding='utf-8'))
assert m['version'] == '0.3.0'
entries = m['runtime']['entries']
assert len(entries) == 1 and entries[0]['name'] == 'render-showcase' and entries[0]['job']
s = entries[0]['input_schema']
p = s['properties']
assert s['required'] == ['mode', 'folder']
assert s['x-solidcraft-preview'] is False
assert list(p)[0] == 'mode'
def test(c, values):
    if 'all' in c: return all(test(x,values) for x in c['all'])
    if 'any' in c: return any(test(x,values) for x in c['any'])
    if 'not' in c: return not test(c['not'],values)
    return c['field'] in values and values[c['field']] == c['eq']
def visible(values):
    # Declaration order is topologically ordered for visibility dependencies.
    active={}
    for k, v in p.items():
        if 'x-solidcraft-visible-when' not in v or test(v['x-solidcraft-visible-when'],active):
            active[k]=values.get(k,v.get('default'))
    return active
checks=0
for mode, advanced, output, lighting in product(['animation','still','resume','rebuild'],[False,True],['png_gif','png'],['three_point','spot','softbox','gpu_path']):
    if mode != 'still' and lighting == 'gpu_path': continue
    v=visible(dict(mode=mode,advanced=advanced,output=output,lighting=lighting))
    assert ('folder' in v)==(mode in ['resume','rebuild'])
    assert ('performance' in v)==('lighting_color' in v)==('frames' in v)==('fps' in v)==('output' in v)==(mode=='animation')
    assert ('stage' in v)==('advanced' in v)==(mode in ['animation','still'])
    assert ('lighting' in v)==(mode=='still' or mode=='animation' and advanced)
    assert ('animation_quality' in v)==('gif_priority' in v)==(mode=='rebuild' or mode=='animation' and advanced and output=='png_gif')
    assert ('rebuild_fps' in v)==(mode=='rebuild')
    assert ('cpu_profile' in v)==(mode in ['animation','still'] and advanced and lighting!='gpu_path')
    assert ('studio_style' in v)==('exposure_ev' in v)==(mode=='still' and advanced and lighting=='gpu_path')
    assert ('zoom_percent' in v)==(mode=='animation' and advanced)
    assert ('still_zoom_percent' in v)==(mode=='still' and advanced)
    if mode=='resume': assert set(v)=={'mode','folder'}
    if mode=='rebuild': assert set(v)=={'mode','folder','animation_quality','gif_priority','rebuild_fps'}
    checks+=1
assert set(visible({'mode':'animation'}))=={'mode','performance','lighting_color','stage','frames','fps','output','advanced'}
assert set(visible({'mode':'still'}))=={'mode','stage','advanced','lighting'}
assert p['lighting']['default']=='three_point'
assert p['frames']['maximum']==48 and p['fps']['maximum']==24 and p['rebuild_fps']['maximum']==24
assert p['zoom_percent']['maximum']==100 and p['still_zoom_percent']['maximum']==150
assert [c['const'] for c in p['lighting']['oneOf'] if c.get('x-solidcraft-when')]==['gpu_path']
assert p['lighting']['oneOf'][-1]['x-solidcraft-when']=={'field':'mode','eq':'still'}
assert json.loads((root/'solidcraft-workshop.json').read_text(encoding='utf-8'))['version']==m['version']
source = (root/'src/lib.rs').read_text(encoding='utf-8')
assert 'const PREVIOUS_UI_VERSION: &str = "0.2.0";' in source
assert 'const PREVIOUS_UNIFIED_VERSION: &str = "0.2.1";' in source
print(f'PASS: {checks} independent conditional-visibility cases; single entry; mode limits; version metadata')
