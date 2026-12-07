"""Write crates/scaffolding-vanilla/src/worldgen/structure/pools.rs from the extracted 26.3 data pack.

Run from the workspace after `worldgen_reference fetch`:

    python crates/scaffolding-vanilla/src/worldgen/testdata/pools.py
        target/worldgen-reference/26.3/datapack/data/minecraft
        crates/scaffolding-vanilla/src/worldgen/structure/pools.rs

It writes each template pool (`worldgen/template_pool`) with its fallback and its elements, the
processor lists (`worldgen/processor_list`) and the inline processor lists of the elements, and
the pool aliases of the jigsaw structures.
"""
import json, os, subprocess, sys

from processors import full, processor, rs, statics

D = sys.argv[1]  # .../datapack/data/minecraft
OUT = sys.argv[2]


def files(folder):
    root = os.path.join(D, 'worldgen', folder)
    out = []
    for dirpath, _, names in os.walk(root):
        for name in names:
            if name.endswith('.json'):
                path = os.path.join(dirpath, name)
                key = os.path.relpath(path, root)[:-5].replace(os.sep, '/')
                out.append(('minecraft:' + key, path))
    return sorted(out)


def list_name(key):
    return 'LIST_' + key.split(':', 1)[1].upper().replace('/', '__')


lists = {}
for key, path in files('processor_list'):
    data = json.load(open(path, encoding='utf-8'))
    lists[key] = [processor(p) for p in data['processors']]

inline = [0]


def processors_of(value):
    if isinstance(value, str):
        return '&' + list_name(full(value))
    inline[0] += 1
    name = f'INLINE_{inline[0]}'
    procs = [processor(p) for p in value['processors']]
    statics.append(f'static {name}: [Processor; {len(procs)}] = [' + ', '.join(procs) + '];')
    return '&' + name


def projection(value):
    return 'Projection::Rigid' if value == 'rigid' else 'Projection::TerrainMatching'


def liquid(element):
    value = element.get('override_liquid_settings')
    if value is None:
        return 'None'
    return 'Some(true)' if value == 'apply_waterlogging' else 'Some(false)'


list_counter = [0]


def element(e):
    t = e['element_type']
    if t == 'minecraft:empty_pool_element':
        return 'Element::Empty'
    if t in ('minecraft:single_pool_element', 'minecraft:legacy_single_pool_element'):
        legacy = 'true' if t == 'minecraft:legacy_single_pool_element' else 'false'
        return (
            f'Element::Single {{ location: {rs(full(e["location"]))}, processors: {processors_of(e["processors"])}, '
            f'projection: {projection(e["projection"])}, legacy: {legacy}, waterlogging: {liquid(e)} }}'
        )
    if t == 'minecraft:feature_pool_element':
        return f'Element::Feature {{ feature: {rs(full(e["feature"]))}, projection: {projection(e["projection"])} }}'
    if t == 'minecraft:list_pool_element':
        list_counter[0] += 1
        name = f'ELEMENTS_{list_counter[0]}'
        inner = []
        for x in e['elements']:
            x = dict(x)
            x['projection'] = e['projection']
            inner.append(element(x))
        statics.append(f'static {name}: [Element; {len(inner)}] = [' + ', '.join(inner) + '];')
        return f'Element::List {{ elements: &{name}, projection: {projection(e["projection"])} }}'
    raise ValueError(t)


pools = []
for key, path in files('template_pool'):
    data = json.load(open(path, encoding='utf-8'))
    elements = [(element(e['element']), e['weight']) for e in data['elements']]
    pools.append((key, full(data['fallback']), elements))


def alias(binding):
    t = binding['type']
    if t == 'minecraft:direct':
        return f'Alias::Direct({rs(full(binding["alias"]))}, {rs(full(binding["target"]))})'
    if t == 'minecraft:random':
        targets = ', '.join(f'({rs(full(x["data"]))}, {x["weight"]})' for x in binding['targets'])
        return f'Alias::Random({rs(full(binding["alias"]))}, &[{targets}])'
    if t == 'minecraft:random_group':
        groups = ', '.join('(&[' + ', '.join(alias(b) for b in g['data']) + f'], {g["weight"]})' for g in binding['groups'])
        return f'Alias::RandomGroup(&[{groups}])'
    raise ValueError(t)


aliases = []
for key, path in files('structure'):
    data = json.load(open(path, encoding='utf-8'))
    if data.get('pool_aliases'):
        aliases.append((key, [alias(b) for b in data['pool_aliases']]))

out = []
w = out.append
w('//! The vanilla 26.3 template pools, processor lists, and pool aliases. `testdata/pools.py` writes')
w('//! this file from the data pack.')
w('')
w('use super::jigsaw::{Alias, Element, Pool, Projection};')
w('use super::processor::{PosTest, Processor, Rule, RuleTest};')
if any('HeightmapType' in x for x in statics + [p for l in lists.values() for p in l]):
    w('use crate::worldgen::feature::HeightmapType;')
w('')
for s in statics:
    w(s)
for key, procs in lists.items():
    w(f'static {list_name(key)}: [Processor; {len(procs)}] = [' + ', '.join(procs) + '];')
w('')
w('/// The processor lists by name.')
w('pub static PROCESSOR_LISTS: &[(&str, &[Processor])] = &[')
for key in lists:
    w(f'\t({rs(key)}, &{list_name(key)}),')
w('];')
w('')
w('/// The template pools, in the order of the names.')
w('pub static POOLS: &[Pool] = &[')
for key, fallback, elements in pools:
    w('\tPool {')
    w(f'\t\tname: {rs(key)},')
    w(f'\t\tfallback: {rs(fallback)},')
    w('\t\telements: &[')
    for e, weight in elements:
        w(f'\t\t\t({e}, {weight}),')
    w('\t\t],')
    w('\t},')
w('];')
w('')
w('/// The pool aliases of the jigsaw structures.')
w('pub static POOL_ALIASES: &[(&str, &[Alias])] = &[')
for key, bindings in aliases:
    w(f'\t({rs(key)}, &[' + ', '.join(bindings) + ']),')
w('];')
open(OUT, 'w', encoding='utf-8', newline='\n').write('\n'.join(out) + '\n')
subprocess.run(['rustfmt', '--edition', '2024', OUT], check=False)
print(f'wrote {OUT}: {len(pools)} pools, {len(lists)} processor lists, {len(aliases)} structures with aliases')
