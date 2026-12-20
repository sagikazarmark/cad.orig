"""Collect active (including build) Rust dependencies by experiment."""
from collections import defaultdict
from subprocess import check_output
import re

packages=defaultdict(list)
for key,package in zip('ABCDEFGHI',['demo','demo','cad-worker','cad-cli','native','webview','lab','lab','lab']):
    cmd=['cargo','tree','--locked','-p',package]
    if key in 'ABCGHI':cmd+=['--target','wasm32-unknown-unknown']
    if key in 'GHI':
        cmd+=['--no-default-features','--features',dict(G='webgpu',H='webgl',I='webgpu,webgl')[key]]
    if key in 'AB':cmd+=['--features',key.lower()]
    features=check_output(cmd+['-e','features'],text=True)
    duplicates=check_output(cmd+['-d'],text=True)
    if key in 'ABGHI':
        assert 'cadrum v' not in features and 'dioxus-native v' not in features
        assert ('three-d v' in features)==(key=='A') and ('wgpu v' in features)==(key!='A')
    if key in 'BEGHI':assert 'wgpu v26.0.1' in features and not re.search('^wgpu v',duplicates,re.M)
    if key=='C':assert 'dioxus v' not in features and 'tiny-skia v' not in features
    lines=check_output(cmd+['-e','normal,build','--format','{p}\t{l}','--prefix','none'],text=True)
    for line in set(lines.splitlines()):
        name,license=line.removesuffix(' (*)').split('\t')
        if ' (/' in name:continue
        if key not in packages[name,license]:packages[name,license].append(key)
print('crate\tdeclared license\texperiments (incl build deps)')
for (name,license),keys in sorted(packages.items()):print(name,license,''.join(keys),sep='\t')
