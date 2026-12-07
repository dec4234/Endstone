"""Write crates/scaffolding-vanilla/src/worldgen/structure/data.rs from the extracted 26.3 data pack.

Run from the workspace after `worldgen_reference fetch`:

    python crates/scaffolding-vanilla/src/worldgen/testdata/structures.py
        target/worldgen-reference/26.3/datapack/data/minecraft
        crates/scaffolding-vanilla/src/worldgen/structure/data.rs

It writes the structure sets, the structures with their biome lists (the tags resolved), the
biome tags of the placements and the start checks, and the start pools of the jigsaw structures.
`check-data` compares the Rust tables with the data pack again.
"""
import json, os, subprocess, sys

D = sys.argv[1]  # .../datapack/data/minecraft
OUT = sys.argv[2]


def load(*parts):
    return json.load(open(os.path.join(D, *parts), encoding='utf-8'))


def short(key):
    return key.split(':', 1)[1] if ':' in key else key


def full(key):
    return key if ':' in key else 'minecraft:' + key


def tag(registry, name):
    """The entries of a tag in order, with nested tags resolved and duplicates removed."""
    out = []
    parts = short(name).split('/')
    parts[-1] += '.json'
    for value in load('tags', 'worldgen', registry, *parts)['values']:
        if isinstance(value, dict):
            value = value['id']
        items = tag(registry, value[1:]) if value.startswith('#') else [full(value)]
        for item in items:
            if item not in out:
                out.append(item)
    return out


def biome_tag(name):
    return tag('biome', name)


def biomes(value):
    if isinstance(value, list):
        return [full(v) for v in value]
    if value.startswith('#'):
        return biome_tag(value[1:])
    return [full(value)]


def rs(s):
    return json.dumps(s)


def str_list(items):
    return '&[' + ', '.join(rs(i) for i in items) + ']'


def f32(v):
    text = repr(float(v))
    return text if '.' in text or 'e' in text else text + '.0'


def anchor(a):
    if 'absolute' in a: return f'VerticalAnchor::Absolute({a["absolute"]})'
    if 'above_bottom' in a: return f'VerticalAnchor::AboveBottom({a["above_bottom"]})'
    if 'below_top' in a: return f'VerticalAnchor::BelowTop({a["below_top"]})'
    raise ValueError(a)


def height(h):
    if isinstance(h, dict) and h.get('type') == 'minecraft:uniform':
        return f'StartHeight::Uniform(UniformHeight {{ min: {anchor(h["min_inclusive"])}, max: {anchor(h["max_inclusive"])} }})'
    if isinstance(h, dict) and h.get('type') == 'minecraft:constant':
        return f'StartHeight::Constant({anchor(h["value"])})'
    return f'StartHeight::Constant({anchor(h)})'


STEPS = ['raw_generation', 'lakes', 'local_modifications', 'underground_structures', 'surface_structures', 'strongholds',
         'underground_ores', 'underground_decoration', 'fluid_springs', 'vegetal_decoration', 'top_layer_modification']
ADAPTATION = {'none': 'None', 'bury': 'Bury', 'beard_thin': 'BeardThin', 'beard_box': 'BeardBox', 'encapsulate': 'Encapsulate'}
HEIGHTMAP = {'WORLD_SURFACE_WG': 'HeightmapType::WorldSurfaceWg', 'OCEAN_FLOOR_WG': 'HeightmapType::OceanFloorWg'}
PORTAL_PLACEMENT = {'on_land_surface': 'OnLandSurface', 'partly_buried': 'PartlyBuried', 'on_ocean_floor': 'OnOceanFloor',
                    'in_mountain': 'InMountain', 'underground': 'Underground', 'in_nether': 'InNether'}

pools = []


def structure_kind(s):
    t = short(s['type'])
    if t == 'jigsaw':
        pool = full(s['start_pool'])
        if pool not in pools:
            pools.append(pool)
        distance = s['max_distance_from_center']
        if isinstance(distance, dict):
            horizontal, vertical = distance['horizontal'], distance.get('vertical', distance['horizontal'])
        else:
            horizontal = vertical = distance
        padding = s.get('dimension_padding', 0)
        if isinstance(padding, dict):
            bottom, top = padding.get('bottom', 0), padding.get('top', 0)
        else:
            bottom = top = padding
        projection = s.get('project_start_to_heightmap')
        jigsaw_name = s.get('start_jigsaw_name')
        return ('StructureKind::Jigsaw(JigsawStructure { '
                f'start_pool: {rs(pool)}, '
                f'start_jigsaw_name: {"Some(" + rs(full(jigsaw_name)) + ")" if jigsaw_name else "None"}, '
                f'size: {s["size"]}, '
                f'start_height: {height(s["start_height"])}, '
                f'project_start_to_heightmap: {"Some(" + HEIGHTMAP[projection] + ")" if projection else "None"}, '
                f'max_distance_from_center: ({horizontal}, {vertical}), '
                f'use_expansion_hack: {str(s["use_expansion_hack"]).lower()}, '
                f'dimension_padding: ({bottom}, {top}) }})')
    if t == 'nether_fossil':
        return f'StructureKind::NetherFossil {{ height: {height(s["height"])} }}'
    if t == 'mineshaft':
        return f'StructureKind::Mineshaft {{ mesa: {str(s["mineshaft_type"] == "mesa").lower()} }}'
    if t == 'ocean_ruin':
        return (f'StructureKind::OceanRuin {{ warm: {str(s["biome_temp"] == "warm").lower()}, '
                f'large_probability: {f32(s["large_probability"])}, cluster_probability: {f32(s["cluster_probability"])} }}')
    if t == 'shipwreck':
        return f'StructureKind::Shipwreck {{ beached: {str(s["is_beached"]).lower()} }}'
    if t == 'ruined_portal':
        setups = []
        for setup in s['setups']:
            setups.append('RuinedPortalSetup { '
                          f'placement: PortalPlacement::{PORTAL_PLACEMENT[setup["placement"]]}, '
                          f'air_pocket_probability: {f32(setup["air_pocket_probability"])}, '
                          f'mossiness: {f32(setup["mossiness"])}, '
                          f'overgrown: {str(setup["overgrown"]).lower()}, '
                          f'vines: {str(setup["vines"]).lower()}, '
                          f'can_be_cold: {str(setup["can_be_cold"]).lower()}, '
                          f'replace_with_blackstone: {str(setup["replace_with_blackstone"]).lower()}, '
                          f'weight: {f32(setup["weight"])} }}')
        return 'StructureKind::RuinedPortal(&[' + ', '.join(setups) + '])'
    simple = {'buried_treasure': 'BuriedTreasure', 'desert_pyramid': 'DesertPyramid', 'end_city': 'EndCity',
              'igloo': 'Igloo', 'jungle_temple': 'JungleTemple', 'woodland_mansion': 'Mansion',
              'ocean_monument': 'OceanMonument', 'stronghold': 'Stronghold', 'swamp_hut': 'SwampHut',
              'fortress': 'NetherFortress'}
    return 'StructureKind::' + simple[t]


lines = []
w = lines.append
w('//! The vanilla 26.3 structure sets, structures, and start pools. `testdata/structures.py` writes')
w('//! this file from the data pack, and `check-data` compares it with the data pack again.')
w('')
w('use super::*;')
w('use crate::worldgen::carver::UniformHeight;')
w('use crate::worldgen::feature::HeightmapType;')
w('use crate::worldgen::material::VerticalAnchor;')
w('')

# Structure sets, in the registry order (the file names in order).
set_names = sorted(short(f)[:-5] for f in os.listdir(os.path.join(D, 'worldgen', 'structure_set')))
w('/// The structure sets (`worldgen/structure_set`), in the registry order.')
w('pub static STRUCTURE_SETS: &[StructureSetDef] = &[')
for name in set_names:
    s = load('worldgen', 'structure_set', name + '.json')
    p = s['placement']
    kind = short(p['type'])
    if kind == 'random_spread':
        spread = 'SpreadType::Triangular' if p.get('spread_type') == 'triangular' else 'SpreadType::Linear'
        placement_kind = f'PlacementKind::RandomSpread {{ spacing: {p["spacing"]}, separation: {p["separation"]}, spread_type: {spread} }}'
    elif kind == 'concentric_rings':
        placement_kind = (f'PlacementKind::ConcentricRings {{ distance: {p["distance"]}, spread: {p["spread"]}, count: {p["count"]}, '
                          f'preferred_biomes: {str_list(biomes(p["preferred_biomes"]))} }}')
    else:
        raise ValueError(kind)
    reduction = {'default': 'Default', 'legacy_type_1': 'LegacyType1', 'legacy_type_2': 'LegacyType2', 'legacy_type_3': 'LegacyType3'}[p.get('frequency_reduction_method', 'default')]
    exclusion = 'None'
    if 'exclusion_zone' in p:
        exclusion = f'Some(ExclusionZone {{ other_set: {rs(full(p["exclusion_zone"]["other_set"]))}, chunk_count: {p["exclusion_zone"]["chunk_count"]} }})'
    offset = p.get('locate_offset', [0, 0, 0])
    entries = ', '.join(f'({rs(full(e["structure"]))}, {e["weight"]})' for e in s['structures'])
    w('\tStructureSetDef {')
    w(f'\t\tname: {rs("minecraft:" + name)},')
    w('\t\tplacement: Placement {')
    w(f'\t\t\tkind: {placement_kind},')
    w(f'\t\t\tsalt: {p["salt"]},')
    w(f'\t\t\tfrequency: {f32(p.get("frequency", 1.0))},')
    w(f'\t\t\treduction: FrequencyReduction::{reduction},')
    w(f'\t\t\texclusion: {exclusion},')
    w(f'\t\t\tlocate_offset: ({offset[0]}, {offset[1]}, {offset[2]}),')
    w('\t\t},')
    w(f'\t\tstructures: &[{entries}],')
    w('\t},')
w('];')
w('')

structure_names = sorted(short(f)[:-5] for f in os.listdir(os.path.join(D, 'worldgen', 'structure')))
w('/// The structures (`worldgen/structure`), in the registry order. The biome lists have the tags')
w('/// resolved.')
w('pub static STRUCTURES: &[StructureDef] = &[')
for name in structure_names:
    s = load('worldgen', 'structure', name + '.json')
    w('\tStructureDef {')
    w(f'\t\tname: {rs("minecraft:" + name)},')
    w(f'\t\tbiomes: {str_list(biomes(s["biomes"]))},')
    w(f'\t\tstep: {STEPS.index(s["step"])},')
    w(f'\t\tterrain_adaptation: TerrainAdaptation::{ADAPTATION[s.get("terrain_adaptation", "none")]},')
    w(f'\t\tkind: {structure_kind(s)},')
    w('\t},')
w('];')
w('')

w('/// The biome tag `minecraft:required_ocean_monument_surrounding`, resolved.')
w(f'pub static REQUIRED_OCEAN_MONUMENT_SURROUNDING: &[&str] = {str_list(biome_tag("required_ocean_monument_surrounding"))};')
w('')

w('/// The structure tags (`tags/worldgen/structure`), with nested tags resolved.')
w('pub static STRUCTURE_TAGS: &[(&str, &[&str])] = &[')
for filename in sorted(os.listdir(os.path.join(D, 'tags', 'worldgen', 'structure'))):
    name = filename.removesuffix('.json')
    w(f'\t({rs(full(name))}, {str_list(tag("structure", name))}),')
w('];')
w('')

w('/// The start pools of the jigsaw structures (`worldgen/template_pool`): the elements and their')
w('/// weights, in the order of the pool.')
w('pub static START_POOLS: &[TemplatePoolDef] = &[')
for pool in pools:
    p = load('worldgen', 'template_pool', *short(pool).split('/')[:-1], short(pool).split('/')[-1] + '.json')
    elements = []
    for e in p['elements']:
        el = e['element']
        t = short(el['element_type'])
        if t == 'single_pool_element':
            elements.append(f'(PoolElement::Single {{ location: {rs(full(el["location"]))}, legacy: false }}, {e["weight"]})')
        elif t == 'legacy_single_pool_element':
            elements.append(f'(PoolElement::Single {{ location: {rs(full(el["location"]))}, legacy: true }}, {e["weight"]})')
        elif t == 'empty_pool_element':
            elements.append(f'(PoolElement::Empty, {e["weight"]})')
        else:
            raise ValueError(f'{pool}: start pool element {t} is not supported')
    w('\tTemplatePoolDef {')
    w(f'\t\tname: {rs(pool)},')
    w(f'\t\telements: &[{", ".join(elements)}],')
    w('\t},')
w('];')
w('')

with open(OUT, 'w', newline='\n', encoding='utf-8') as out:
    out.write('\n'.join(lines))
print(f'wrote {OUT}: {len(set_names)} sets, {len(structure_names)} structures, {len(pools)} start pools')
