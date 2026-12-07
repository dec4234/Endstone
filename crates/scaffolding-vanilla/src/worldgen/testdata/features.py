"""Write crates/scaffolding-vanilla/src/worldgen/feature/overworld.rs or feature/nether.rs from the extracted
26.3 data pack.

Run from the workspace after `worldgen_reference fetch`:

    python crates/scaffolding-vanilla/src/worldgen/testdata/features.py
        target/worldgen-reference/26.3/datapack/data/minecraft/worldgen
        crates/scaffolding-vanilla/src/worldgen/feature/overworld.rs [overworld]

    python crates/scaffolding-vanilla/src/worldgen/testdata/features.py
        target/worldgen-reference/26.3/datapack/data/minecraft/worldgen
        crates/scaffolding-vanilla/src/worldgen/feature/nether.rs nether

A feature type, modifier, or provider that the Rust code does not have yet gives
`Feature::Unsupported` with no placement.
"""
import json, os, sys

import processors

D = sys.argv[1]  # .../datapack/data/minecraft/worldgen
OUT = sys.argv[2]
DIMENSION = sys.argv[3] if len(sys.argv) > 3 else 'overworld'
if DIMENSION not in ('overworld', 'nether'):
    sys.exit('the dimension must be overworld or nether')
NETHER = {'nether_wastes','soul_sand_valley','crimson_forest','warped_forest','basalt_deltas'}
END = {'the_end','end_highlands','end_midlands','small_end_islands','end_barrens','the_void'}

def load(kind, key):
    return json.load(open(os.path.join(D, kind, key.split(':')[1] + '.json')))

class Unsupported(Exception):
    pass

def rs(s):
    return json.dumps(s)

def state(v):
    if isinstance(v, str):
        return f's({rs(v)})'
    name = v.get('id', v.get('Name'))
    props = v.get('properties', v.get('Properties'))
    if props:
        name += '[' + ','.join(f'{k}={props[k]}' for k in sorted(props)) + ']'
    return f's({rs(name)})'

def anchor(a):
    if 'absolute' in a: return f'VerticalAnchor::Absolute({a["absolute"]})'
    if 'above_bottom' in a: return f'VerticalAnchor::AboveBottom({a["above_bottom"]})'
    if 'below_top' in a: return f'VerticalAnchor::BelowTop({a["below_top"]})'
    raise Unsupported('anchor')

def intp(v):
    if isinstance(v, int):
        return f'IntProvider::Constant({v})'
    t = v['type']
    if t == 'minecraft:constant': return f'IntProvider::Constant({v["value"]})'
    if t == 'minecraft:uniform': return f'IntProvider::Uniform {{ min: {v["min_inclusive"]}, max: {v["max_inclusive"]} }}'
    if t == 'minecraft:biased_to_bottom': return f'IntProvider::BiasedToBottom {{ min: {v["min_inclusive"]}, max: {v["max_inclusive"]} }}'
    if t == 'minecraft:trapezoid': return f'IntProvider::Trapezoid {{ min: {v["min"]}, max: {v["max"]}, plateau: {v["plateau"]} }}'
    if t == 'minecraft:clamped': return f'IntProvider::Clamped {{ source: Box::new({intp(v["source"])}), min: {v["min_inclusive"]}, max: {v["max_inclusive"]} }}'
    if t == 'minecraft:clamped_normal':
        return (f'IntProvider::ClampedNormal {{ mean: {float(v["mean"])!r}, deviation: {float(v["deviation"])!r}, '
                f'min: {v["min_inclusive"]}, max: {v["max_inclusive"]} }}')
    if t == 'minecraft:weighted_list':
        return 'IntProvider::WeightedList(vec![' + ', '.join(f'({intp(e["data"])}, {e["weight"]})' for e in v['distribution']) + '])'
    raise Unsupported('int provider ' + t)

def int_bounds(v):
    if isinstance(v, int):
        return v, v
    if v['type'] == 'minecraft:clamped':
        lo, hi = int_bounds(v['source'])
        clamp = lambda n: min(v['max_inclusive'], max(v['min_inclusive'], n))
        return clamp(lo), clamp(hi)
    if v['type'] == 'minecraft:uniform':
        return v['min_inclusive'], v['max_inclusive']
    raise Unsupported('int bounds ' + v['type'])

def floatp(v):
    if isinstance(v, (int, float)):
        return f'FloatProvider::Constant({float(v)!r})'
    t = v['type']
    if t == 'minecraft:uniform':
        return f'FloatProvider::Uniform {{ min: {float(v["min_inclusive"])!r}, max: {float(v["max_exclusive"])!r} }}'
    if t == 'minecraft:clamped_normal':
        return (f'FloatProvider::ClampedNormal {{ mean: {float(v["mean"])!r}, deviation: {float(v["deviation"])!r}, '
                f'min: {float(v["min"])!r}, max: {float(v["max"])!r} }}')
    raise Unsupported('float provider ' + t)

def heightp(v):
    if 'type' not in v:
        return f'HeightProvider::Constant({anchor(v)})'
    t = v['type']
    if t == 'minecraft:constant': return f'HeightProvider::Constant({anchor(v["value"])})'
    if t == 'minecraft:uniform': return f'HeightProvider::Uniform(UniformHeight {{ min: {anchor(v["min_inclusive"])}, max: {anchor(v["max_inclusive"])} }})'
    if t == 'minecraft:trapezoid': return f'HeightProvider::Trapezoid {{ min: {anchor(v["min_inclusive"])}, max: {anchor(v["max_inclusive"])}, plateau: {v.get("plateau", 0)} }}'
    if t == 'minecraft:very_biased_to_bottom': return f'HeightProvider::VeryBiasedToBottom {{ min: {anchor(v["min_inclusive"])}, max: {anchor(v["max_inclusive"])}, inner: {v.get("inner", 1)} }}'
    raise Unsupported('height provider ' + t)

def height_anchor(a):
    if 'relative_to_sea_level' in a:
        return f'HeightAnchor::RelativeToSeaLevel({a["relative_to_sea_level"]})'
    return f'HeightAnchor::Anchor({anchor(a)})'

def offset(p):
    o = p.get('offset', [0, 0, 0])
    return f'({o[0]}, {o[1]}, {o[2]})'

def names(v):
    return [v] if isinstance(v, str) else v

def block_set(v):
    if isinstance(v, str) and v.startswith('#'):
        return f'BlockSet::tag({rs(v[1:])})'
    return 'BlockSet::blocks([' + ', '.join(map(rs, names(v))) + '])'

DIRECTIONS = {'up': 'Top', 'down': 'Bottom', 'north': 'North', 'south': 'South', 'east': 'East', 'west': 'West'}

def direction(v):
    return 'BlockFace::' + DIRECTIONS[v]

def boolean(v):
    return str(v).lower()

def pred(p):
    t = p['type']
    if t == 'minecraft:true': return 'BlockPredicate::True'
    if t == 'minecraft:matching_blocks':
        return f'BlockPredicate::MatchingBlocks {{ offset: {offset(p)}, blocks: BlockSet::blocks([{", ".join(rs(n) for n in names(p["blocks"]))}]) }}'
    if t == 'minecraft:matching_block_tag':
        return f'BlockPredicate::MatchingBlocks {{ offset: {offset(p)}, blocks: BlockSet::tag({rs(p["tag"])}) }}'
    if t == 'minecraft:matching_fluids':
        return f'BlockPredicate::MatchingFluids {{ offset: {offset(p)}, fluids: fluids(&[{", ".join(rs(n) for n in names(p["fluids"]))}]) }}'
    if t == 'minecraft:inside_world_bounds':
        return f'BlockPredicate::InsideWorldBounds {{ offset: {offset(p)} }}'
    if t == 'minecraft:solid':
        return f'BlockPredicate::Solid {{ offset: {offset(p)} }}'
    if t == 'minecraft:has_sturdy_face':
        return f'BlockPredicate::HasSturdyFace {{ offset: {offset(p)}, face: {direction(p["direction"])} }}'
    if t == 'minecraft:would_survive':
        return f'BlockPredicate::WouldSurvive {{ offset: {offset(p)}, state: {state(p["state"])} }}'
    if t == 'minecraft:replaceable':
        return f'BlockPredicate::Replaceable {{ offset: {offset(p)} }}'
    if t == 'minecraft:all_of': return 'BlockPredicate::AllOf(vec![' + ', '.join(pred(x) for x in p['predicates']) + '])'
    if t == 'minecraft:any_of': return 'BlockPredicate::AnyOf(vec![' + ', '.join(pred(x) for x in p['predicates']) + '])'
    if t == 'minecraft:not': return f'BlockPredicate::Not(Box::new({pred(p["predicate"])}))'
    if t == 'minecraft:height_range':
        return f'BlockPredicate::HeightRange {{ min: {height_anchor(p["min_inclusive"])}, max: {height_anchor(p["max_inclusive"])} }}'
    if t == 'minecraft:volume_match':
        lo, hi = p['min'], p['max']
        return (f'BlockPredicate::VolumeMatch {{ min: ({lo[0]}, {lo[1]}, {lo[2]}), max: ({hi[0]}, {hi[1]}, {hi[2]}), '
                f'predicate: Box::new({pred(p["match"])}) }}')
    raise Unsupported('block predicate ' + t)

HEIGHTMAPS = {'WORLD_SURFACE_WG': 'WorldSurfaceWg', 'WORLD_SURFACE': 'WorldSurface', 'OCEAN_FLOOR_WG': 'OceanFloorWg', 'OCEAN_FLOOR': 'OceanFloor', 'MOTION_BLOCKING': 'MotionBlocking', 'MOTION_BLOCKING_NO_LEAVES': 'MotionBlockingNoLeaves'}

def modifier(m):
    t = m['type']
    if t == 'minecraft:biome': return 'Placement::Biome'
    if t == 'minecraft:in_square': return 'Placement::InSquare'
    if t == 'minecraft:rarity_filter': return f'Placement::Rarity({m["chance"]})'
    if t == 'minecraft:random_chance': return f'Placement::RandomChance({float(m["chance"])!r})'
    if t == 'minecraft:randomly_selected':
        return 'Placement::RandomlySelected(vec![' + ', '.join(map(modifier, m['placements'])) + '])'
    if t == 'minecraft:cuboid':
        return (f'Placement::Cuboid {{ xz_size: {intp(m["xz_size"])}, y_size: {intp(m["y_size"])}, '
                f'include_edges: {boolean(m["include_edges"])}, include_interior: {boolean(m["include_interior"])} }}')
    if t == 'minecraft:heightmap': return f'Placement::Heightmap(HeightmapType::{HEIGHTMAPS[m["heightmap"]]})'
    if t == 'minecraft:offset': return f'Placement::Offset {{ x: {intp(m["x"])}, y: {intp(m["y"])}, z: {intp(m["z"])} }}'
    if t == 'minecraft:count': return f'Placement::Count({intp(m["count"])})'
    if t == 'minecraft:count_on_every_layer': return f'Placement::CountOnEveryLayer({intp(m["count"])})'
    if t == 'minecraft:height_range': return f'Placement::HeightRange({heightp(m["height"])})'
    if t == 'minecraft:fixed_placement': return 'Placement::Fixed(vec![' + ', '.join(f'({p[0]}, {p[1]}, {p[2]})' for p in m['positions']) + '])'
    if t == 'minecraft:block_predicate_filter': return f'Placement::BlockPredicate({pred(m["predicate"])})'
    if t == 'minecraft:surface_water_depth_filter': return f'Placement::SurfaceWaterDepth({m["max_water_depth"]})'
    if t == 'minecraft:surface_relative_threshold_filter':
        return f'Placement::SurfaceRelativeThreshold {{ heightmap: HeightmapType::{HEIGHTMAPS[m["heightmap"]]}, min: {m.get("min_inclusive", -2147483648)}, max: {m.get("max_inclusive", 2147483647)} }}'
    if t == 'minecraft:environment_scan':
        step = {'up': 1, 'down': -1}[m['direction_of_search']]
        allowed = pred(m['allowed_search_condition']) if 'allowed_search_condition' in m else 'BlockPredicate::True'
        return f'Placement::EnvironmentScan {{ step: {step}, target: {pred(m["target_condition"])}, allowed: {allowed}, max_steps: {m["max_steps"]} }}'
    if t == 'minecraft:noise_threshold_count':
        return f'Placement::NoiseThresholdCount {{ noise_level: {float(m["noise_level"])!r}, below: {m["below_noise"]}, above: {m["above_noise"]} }}'
    if t == 'minecraft:noise_based_count':
        return f'Placement::NoiseBasedCount {{ ratio: {m["noise_to_count_ratio"]}, factor: {float(m["noise_factor"])!r}, offset: {float(m.get("noise_offset", 0.0))!r} }}'
    raise Unsupported('modifier ' + t)

def rule(r):
    t = r['predicate_type']
    if t == 'minecraft:always_true': return 'RuleTest::AlwaysTrue'
    if t == 'minecraft:tag_match': return f'RuleTest::Blocks(BlockSet::tag({rs(r["tag"])}))'
    if t == 'minecraft:block_match': return f'RuleTest::Blocks(BlockSet::blocks([{rs(r["block"])}]))'
    if t == 'minecraft:height_match': return f'RuleTest::Height {{ min: {r["min_inclusive"]}, max: {r["max_inclusive"]} }}'
    if t == 'minecraft:all_of': return 'RuleTest::AllOf(vec![' + ', '.join(rule(x) for x in r['rules']) + '])'
    if t == 'minecraft:any_of': return 'RuleTest::AnyOf(vec![' + ', '.join(rule(x) for x in r['rules']) + '])'
    if t == 'minecraft:not': return f'RuleTest::Not(Box::new({rule(r["rule"])}))'
    raise Unsupported('rule test ' + t)

def state_provider(p):
    if isinstance(p, str) or 'id' in p:
        return f'StateProvider {{ fallback: {state(p)}, rules: vec![] }}'
    if p['type'] == 'minecraft:rule_based':
        rules = ', '.join(f'({pred(r["if_true"])}, {state(r["then"])})' for r in p['rules'])
        return f'StateProvider {{ fallback: {state(p["fallback"])}, rules: vec![{rules}] }}'
    raise Unsupported('state provider ' + p['type'])

def provider_noise(seed, noise, scale):
    normalization = {True: 'Enabled', False: 'Disabled', 'legacy': 'Legacy'}[noise.get('normalize', True)]
    amplitudes = ', '.join(repr(float(a)) for a in noise.get('amplitude_modifiers', []))
    return (f'ProviderNoise::new({seed}, NoiseParameters {{ base_octave: {noise["base_octave"]}, '
            f'base_amplitude: {float(noise.get("base_amplitude", 1))!r}, octave_count: {noise.get("octave_count", 1)}, '
            f'normalize: Normalization::{normalization}, amplitude_modifiers: vec![{amplitudes}] }}, {float(scale)!r})')

def state_list(values):
    return 'vec![' + ', '.join(map(state, values)) + ']'

def plant_provider(p):
    if isinstance(p, str):
        name = p.split(':')[1]
        path = os.path.join(D, 'block_state_provider', name + '.json')
        if os.path.isfile(path):
            return plant_provider(load('block_state_provider', p))
    if isinstance(p, str) or 'id' in p:
        return f'PlantStateProvider::Constant({state(p)})'
    t = p['type']
    if t == 'minecraft:weighted':
        entries = ', '.join(f'({state(e["data"])}, {e["weight"]})' for e in p['entries'])
        return f'PlantStateProvider::Weighted(vec![{entries}])'
    if t == 'minecraft:rule_based':
        rules = ', '.join(f'({pred(r["if_true"])}, {state(r["then"])})' for r in p['rules'])
        fallback = f'Some({state(p["fallback"])})' if 'fallback' in p else 'None'
        return f'PlantStateProvider::RuleBased {{ fallback: {fallback}, rules: vec![{rules}] }}'
    if t == 'minecraft:randomized_int':
        return (f'PlantStateProvider::RandomizedInt {{ source: Box::new({plant_provider(p["source"])}), '
                f'property: {rs(p["property"])}, values: {intp(p["values"])} }}')
    if t in ('minecraft:noise', 'minecraft:dual_noise', 'minecraft:noise_threshold'):
        noise = provider_noise(p['seed'], p['noise'], p['scale'])
        if t == 'minecraft:noise':
            return f'PlantStateProvider::Noise {{ noise: {noise}, states: {state_list(p["states"])} }}'
        if t == 'minecraft:dual_noise':
            slow = provider_noise(p['seed'], p['slow_noise'], p['slow_scale'])
            lo, hi = p['variety']
            return f'PlantStateProvider::DualNoise {{ noise: {noise}, slow: {slow}, variety: ({lo}, {hi}), states: {state_list(p["states"])} }}'
        return (f'PlantStateProvider::NoiseThreshold {{ noise: {noise}, threshold: {float(p["threshold"])!r}, '
                f'high_chance: {float(p["high_chance"])!r}, default_state: {state(p["default_state"])}, '
                f'low: {state_list(p["low_states"])}, high: {state_list(p["high_states"])} }}')
    raise Unsupported('plant state provider ' + t)

def placed_feature(p):
    key = p if isinstance(p, str) else ''
    if key:
        p = load('placed_feature', key)
    try:
        body = feature(p['feature'])
    except Unsupported:
        body = f'Feature::Unsupported({rs(feature_type(p["feature"]))})'
    try:
        mods = ', '.join(map(modifier, p['placement']))
    except Unsupported:
        return f'unsupported({rs(key)}, {rs(feature_type(p["feature"]))})'
    return f'PlacedFeature {{ key: {rs(key)}, feature: {body}, placement: vec![{mods}] }}'

def selector(f, t):
    if t == 'random_boolean_selector':
        return f'Selector::Boolean {{ yes: Box::new({placed_feature(f["feature_true"])}), no: Box::new({placed_feature(f["feature_false"])}) }}'
    if t == 'random_selector':
        choices = ', '.join(f'({placed_feature(e["feature"])}, {float(e["chance"])!r})' for e in f['features'])
        return f'Selector::Random {{ choices: vec![{choices}], fallback: Box::new({placed_feature(f["default"])}) }}'
    if t == 'weighted_random_selector':
        entries = ', '.join(f'({placed_feature(e["data"])}, {e["weight"]})' for e in f['features'])
        return f'Selector::Weighted(vec![{entries}])'
    variant = 'Sequence' if t == 'sequence' else 'Uniform'
    return f'Selector::{variant}(vec![' + ', '.join(map(placed_feature, f['features'])) + '])'

def trunk_placer(p):
    kind = p['type'].removeprefix('minecraft:').removesuffix('_trunk_placer')
    simple = {'straight': 'Straight', 'giant': 'Giant', 'mega_jungle': 'MegaJungle',
              'forking': 'Forking', 'dark_oak': 'DarkOak', 'fancy': 'Fancy'}
    if kind in simple:
        return 'Trunk::' + simple[kind]
    if kind == 'bending':
        return f'Trunk::Bending {{ min_leaf_height: {p.get("min_height_for_leaves", 1)}, length: {intp(p["bend_length"])} }}'
    if kind == 'upwards_branching':
        return (f'Trunk::Upward {{ through: {block_set(p["can_grow_through"])}, chance: {float(p["place_branch_per_log_probability"])!r}, '
                f'length: {intp(p["extra_branch_length"])}, steps: {intp(p["extra_branch_steps"])} }}')
    if kind == 'cherry':
        start = p['branch_start_offset_from_top']
        return (f'Trunk::Cherry {{ count: {intp(p["branch_count"])}, horizontal: {intp(p["branch_horizontal_length"])}, '
                f'start: ({start["min_inclusive"]}, {start["max_inclusive"]}), end: {intp(p["branch_end_offset_from_top"])} }}')
    if kind == 'poplar':
        return f'Trunk::Poplar {{ branches: {intp(p["branch_amount"])}, above_branches: {intp(p["trunk_height_above_branches"])} }}'
    raise Unsupported('trunk placer ' + kind)


def foliage_placer(p):
    kind = p['type'].removeprefix('minecraft:').removesuffix('_foliage_placer')
    if kind in ('blob', 'bush', 'fancy', 'jungle'):
        shape = f'{kind.title()}({p["height"]})'
    elif kind in ('acacia', 'dark_oak'):
        shape = kind.title().replace('_', '')
    elif kind in ('pine', 'spruce', 'mega_pine'):
        field = {'pine': 'height', 'spruce': 'trunk_height', 'mega_pine': 'crown_height'}[kind]
        shape = f'{kind.title().replace("_", "")}({intp(p[field])})'
    elif kind == 'random_spread':
        shape = f'Spread {{ height: {intp(p["foliage_height"])}, attempts: {p["leaf_placement_attempts"]} }}'
    elif kind == 'cherry':
        shape = (f'Cherry {{ height: {intp(p["height"])}, bottom_hole: {float(p["wide_bottom_layer_hole_chance"])!r}, '
                 f'corner_hole: {float(p["corner_hole_chance"])!r}, hanging: {float(p["hanging_leaves_chance"])!r}, '
                 f'extension: {float(p["hanging_leaves_extension_chance"])!r} }}')
    elif kind == 'poplar':
        shape = f'Poplar {{ height: {intp(p["height"])}, side_hole: {float(p["side_hole_chance"])!r} }}'
    else:
        raise Unsupported('foliage placer ' + kind)
    return f'Foliage {{ kind: FoliageKind::{shape}, radius: {intp(p["radius"])}, offset: {intp(p["offset"])} }}'


def root_placer(p):
    if p is None:
        return 'None'
    if p['type'] != 'minecraft:mangrove_root_placer':
        raise Unsupported('root placer ' + p['type'])
    above = p.get('above_root_placement')
    above = (f'Some(({float(above["above_root_placement_chance"])!r}, '
             f'{plant_provider(above["above_root_provider"])}))') if above else 'None'
    roots = p['mangrove_root_placement']
    return (f'Some(MangroveRoots {{ trunk_offset: {intp(p["trunk_offset_y"])}, state: {plant_provider(p["root_provider"])}, '
            f'above: {above}, through: {block_set(roots["can_grow_through"])}, muddy: {block_set(roots["muddy_roots_in"])}, '
            f'muddy_state: {plant_provider(roots["muddy_roots_provider"])}, width: {roots["max_root_width"]}, '
            f'length: {roots["max_root_length"]}, skew: {float(roots["random_skew_chance"])!r} }})')


def decorator(d):
    kind = d['type'].removeprefix('minecraft:')
    if kind == 'trunk_vine':
        return 'Decorator::TrunkVine'
    chance_variants = {'leave_vine': 'LeafVine', 'cocoa': 'Cocoa', 'beehive': 'Beehive',
                       'creaking_heart': 'CreakingHeart', 'shelf_mushroom': 'ShelfMushroom'}
    if kind in chance_variants:
        return f'Decorator::{chance_variants[kind]}({float(d["probability"])!r})'
    if kind == 'alter_ground':
        return f'Decorator::AlterGround({plant_provider(d["provider"])})'
    if kind == 'place_on_ground':
        return (f'Decorator::OnGround {{ state: {plant_provider(d["block_state_provider"])}, '
                f'height: {d.get("height", 1)}, radius: {d.get("radius", 2)}, tries: {d.get("tries", 128)} }}')
    if kind in ('attached_to_logs', 'attached_to_leaves'):
        variant = 'AttachedToLogs' if kind == 'attached_to_logs' else 'AttachedToLeaves'
        directions = ', '.join(map(direction, d['directions']))
        extra = (f', radius: {d["exclusion_radius_xz"]}, height: {d["exclusion_radius_y"]}, '
                 f'required_empty: {d["required_empty_blocks"]}') if kind == 'attached_to_leaves' else ''
        return (f'Decorator::{variant} {{ state: {plant_provider(d["block_provider"])}, '
                f'directions: vec![{directions}], chance: {float(d["probability"])!r}{extra} }}')
    if kind == 'pale_moss':
        return (f'Decorator::PaleMoss {{ ground: {float(d["ground_probability"])!r}, trunk: {float(d["trunk_probability"])!r}, '
                f'leaves: {float(d["leaves_probability"])!r}, patch: Box::new({feature("minecraft:pale_moss_patch")}) }}')
    raise Unsupported('tree decorator ' + kind)


def decorators(values):
    return 'vec![' + ', '.join(map(decorator, values)) + ']'


def tree(f):
    trunk = f['trunk_placer']
    height = f'({trunk["base_height"]}, {trunk["height_rand_a"]}, {trunk["height_rand_b"]})'
    size = f['minimum_size']
    if size['type'] == 'minecraft:three_layers_feature_size':
        middle = f'Some(({size.get("upper_limit", 1)}, {size.get("middle_size", 1)}))'
    elif size['type'] == 'minecraft:two_layers_feature_size':
        middle = 'None'
    else:
        raise Unsupported('feature size ' + size['type'])
    clipped = f'Some({size["min_clipped_height"]})' if 'min_clipped_height' in size else 'None'
    clearance = (f'Clearance {{ limit: {size.get("limit", 1)}, lower: {size.get("lower_size", 0)}, '
                 f'middle: {middle}, upper: {size.get("upper_size", 1)}, min_clipped: {clipped} }}')
    return (f'Feature::Tree(Box::new(Tree {{ height: {height}, trunk: {trunk_placer(trunk)}, log: {plant_provider(f["trunk_provider"])}, '
            f'soil: {plant_provider(f["below_trunk_provider"])}, foliage: {foliage_placer(f["foliage_placer"])}, '
            f'leaves: {plant_provider(f["foliage_provider"])}, roots: {root_placer(f.get("root_placer"))}, clearance: {clearance}, '
            f'ignore_vines: {boolean(f.get("ignore_vines", False))}, decorators: {decorators(f["decorators"])} }}))')


def geode(f):
    b, layers, crack = f['blocks'], f['layers'], f['crack']
    thresholds = [float(layers.get(k, default)) for k, default in [('filling', 1.7), ('inner_layer', 2.2), ('middle_layer', 3.2), ('outer_layer', 4.2)]]
    wall = f.get('outer_wall_distance', {'type': 'minecraft:uniform', 'min_inclusive': 4, 'max_inclusive': 5})
    points = f.get('distribution_points', {'type': 'minecraft:uniform', 'min_inclusive': 3, 'max_inclusive': 4})
    offset = f.get('point_offset', {'type': 'minecraft:uniform', 'min_inclusive': 1, 'max_inclusive': 2})
    return (f'Feature::Geode(Box::new(Geode {{ filling: {plant_provider(b["filling_provider"])}, inner: {plant_provider(b["inner_layer_provider"])}, '
            f'alternate: {plant_provider(b["alternate_inner_layer_provider"])}, middle: {plant_provider(b["middle_layer_provider"])}, '
            f'outer: {plant_provider(b["outer_layer_provider"])}, buds: {state_list(b["inner_placements"])}, '
            f'protected: {block_set(b["cannot_replace"])}, invalid: {block_set(b["invalid_blocks"])}, invalid_threshold: {f["invalid_blocks_threshold"]}, '
            f'layers: {thresholds}, crack_chance: {float(crack.get("generate_crack_chance", 1.0))!r}, '
            f'crack_size: {float(crack.get("base_crack_size", 2.0))!r}, crack_point_offset: {crack.get("crack_point_offset", 2)}, '
            f'bud_chance: {float(f.get("use_potential_placements_chance", 0.35))!r}, alternate_chance: {float(f.get("use_alternate_layer0_chance", 0.0))!r}, '
            f'buds_require_alternate: {boolean(f.get("placements_require_layer0_alternate", True))}, wall_distance: {intp(wall)}, max_wall_distance: {int_bounds(wall)[1]}, '
            f'distribution_points: {intp(points)}, point_offset: {intp(offset)}, min_offset: {f.get("min_gen_offset", -16)}, '
            f'max_offset: {f.get("max_gen_offset", 16)}, noise_multiplier: {float(f.get("noise_multiplier", 0.05))!r} }}))')


def speleothem_blocks(f):
    return (f'SpeleothemBlocks {{ base: {state(f["base_block"])}, pointed: {state(f["pointed_block"])}, '
            f'replaceable: {block_set(f["replaceable_blocks"])} }}')


def feature(f):
    if isinstance(f, str):
        f = load('feature', f)
    t = f['type']
    if t == 'minecraft:tree':
        return tree(f)
    if t == 'minecraft:geode':
        return geode(f)
    if t == 'minecraft:spike':
        return f'Feature::IceSpike(IceSpike {{ state: {state(f["state"])}, ground: {pred(f["can_place_on"])}, replaceable: {pred(f["can_replace"])} }})'
    if t == 'minecraft:monster_room':
        return 'Feature::MonsterRoom'
    if t == 'minecraft:speleothem':
        return (f'Feature::Speleothem(Speleothem {{ blocks: {speleothem_blocks(f)}, tall_chance: {float(f.get("chance_of_taller_generation", 0.2))!r}, '
                f'spread_chance: {float(f.get("chance_of_directional_spread", 0.7))!r}, radius_two_chance: {float(f.get("chance_of_spread_radius2", 0.5))!r}, '
                f'radius_three_chance: {float(f.get("chance_of_spread_radius3", 0.5))!r} }})')
    if t == 'minecraft:speleothem_cluster':
        return (f'Feature::SpeleothemCluster(Box::new(SpeleothemCluster {{ blocks: {speleothem_blocks(f)}, search_range: {f["floor_to_ceiling_search_range"]}, '
                f'height: {intp(f["height"])}, radius: {intp(f["radius"])}, max_height_difference: {f["max_stalagmite_stalactite_height_diff"]}, '
                f'height_deviation: {f["height_deviation"]}, base_thickness: {intp(f["speleothem_block_layer_thickness"])}, '
                f'density: {floatp(f["density"])}, wetness: {floatp(f["wetness"])}, edge_chance: {float(f["chance_of_speleothem_at_max_distance_from_center"])!r}, '
                f'edge_distance: {f["max_distance_from_edge_affecting_chance_of_speleothem"]}, height_bias_distance: {f["max_distance_from_center_affecting_height_bias"]} }}))')
    if t == 'minecraft:large_dripstone':
        lo, hi = int_bounds(f['column_radius'])
        return (f'Feature::LargeDripstone(Box::new(LargeDripstone {{ replaceable: {block_set(f["replaceable_blocks"])}, '
                f'search_range: {f.get("floor_to_ceiling_search_range", 30)}, min_radius: {lo}, max_radius: {hi}, '
                f'height_scale: {floatp(f["height_scale"])}, radius_to_height: {float(f["max_column_radius_to_cave_height_ratio"])!r}, '
                f'ceiling_bluntness: {floatp(f["stalactite_bluntness"])}, floor_bluntness: {floatp(f["stalagmite_bluntness"])}, '
                f'wind_speed: {floatp(f["wind_speed"])}, min_wind_radius: {f["min_radius_for_wind"]}, min_wind_bluntness: {float(f["min_bluntness_for_wind"])!r} }}))')
    if t == 'minecraft:sculk_patch':
        fields = ', '.join(f'{key}: {f[key]}' for key in ('charge_count', 'amount_per_charge', 'spread_attempts', 'spread_rounds', 'growth_rounds'))
        return f'Feature::SculkPatch(SculkPatch {{ {fields} }})'
    if t == 'minecraft:fallen_tree':
        return (f'Feature::FallenTree(FallenTree {{ log: {plant_provider(f["trunk_provider"])}, length: {intp(f["log_length"])}, '
                f'stump_decorators: {decorators(f["stump_decorators"])}, log_decorators: {decorators(f["log_decorators"])} }})')
    if t in ('minecraft:huge_red_mushroom', 'minecraft:huge_brown_mushroom'):
        return (f'Feature::HugeMushroom(HugeMushroom {{ red: {boolean(t == "minecraft:huge_red_mushroom")}, '
                f'cap: {plant_provider(f["cap_provider"])}, stem: {plant_provider(f["stem_provider"])}, '
                f'radius: {f.get("foliage_radius", 2)}, ground: {pred(f["can_place_on"])} }})')
    if t in ('minecraft:ore', 'minecraft:scattered_ore'):
        targets = ', '.join(f'({rule(x["target"])}, {state(x["state"])})' for x in f['targets'])
        variant = 'Ore' if t == 'minecraft:ore' else 'ScatteredOre'
        return f'Feature::{variant}(Ore {{ targets: vec![{targets}], size: {f["size"]}, discard_chance: {float(f["discard_chance_on_air_exposure"])!r} }})'
    if t == 'minecraft:freeze_top_layer':
        return 'Feature::FreezeTopLayer'
    if t == 'minecraft:disk':
        return (f'Feature::Disk(Disk {{ state: {state_provider(f["state_provider"])}, target: {pred(f["target"])}, '
                f'radius: {intp(f["radius"])}, half_height: {f["half_height"]} }})')
    if t == 'minecraft:lake':
        return (f'Feature::Lake(Lake {{ fluid: {state_provider(f["fluid"])}, barrier: {state_provider(f["barrier"])}, '
                f'can_place: {pred(f["can_place_feature"])}, can_replace_with_air_or_fluid: {pred(f["can_replace_with_air_or_fluid"])}, '
                f'can_replace_with_barrier: {pred(f["can_replace_with_barrier"])} }})')
    if t == 'minecraft:spring_feature':
        # The overworld entries use source fluids. Their legacy block state has level 0.
        fluid = f['state']['id']
        if fluid not in ('minecraft:water', 'minecraft:lava'):
            raise Unsupported('spring fluid ' + fluid)
        blocks = ', '.join(rs(n) for n in names(f['valid_blocks']))
        return (f'Feature::Spring(Spring {{ state: {state(fluid)}, requires_block_below: {str(f.get("requires_block_below", True)).lower()}, '
                f'rock_count: {f.get("rock_count", 4)}, hole_count: {f.get("hole_count", 1)}, valid_blocks: BlockSet::blocks([{blocks}]) }})')
    if t == 'minecraft:block_blob':
        return f'Feature::BlockBlob(BlockBlob {{ state: {state(f["state"])}, can_place_on: {pred(f["can_place_on"])} }})'
    if t == 'minecraft:underwater_magma':
        return (f'Feature::UnderwaterMagma(UnderwaterMagma {{ floor_search_range: {f["floor_search_range"]}, '
                f'radius: {f["placement_radius_around_floor"]}, probability: {f["placement_probability_per_valid_position"]} }})')
    if t == 'minecraft:blue_ice':
        return 'Feature::BlueIce'
    if t == 'minecraft:iceberg':
        return f'Feature::Iceberg(Iceberg {{ state: {state(f["state"])} }})'
    if t == 'minecraft:simple_block':
        return f'Feature::SimpleBlock({plant_provider(f["to_place"])})'
    if t == 'minecraft:block_column':
        layers = ', '.join(f'({intp(layer["height"])}, {plant_provider(layer["provider"])})' for layer in f['layers'])
        return (f'Feature::BlockColumn(BlockColumn {{ layers: vec![{layers}], direction: {direction(f["direction"])}, '
                f'allowed_placement: {pred(f["allowed_placement"])}, prioritize_tip: {boolean(f["prioritize_tip"])} }})')
    if t == 'minecraft:bamboo':
        return f'Feature::Bamboo({float(f["probability"])!r})'
    if t == 'minecraft:vines':
        return 'Feature::Vines'
    if t == 'minecraft:multiface_growth':
        return (f'Feature::MultifaceGrowth(MultifaceGrowth {{ state: {state(f["block"])}, search_range: {f.get("search_range", 10)}, '
                f'floor: {boolean(f.get("can_place_on_floor", False))}, ceiling: {boolean(f.get("can_place_on_ceiling", False))}, '
                f'walls: {boolean(f.get("can_place_on_wall", False))}, spread_chance: {float(f.get("chance_of_spreading", 0.5))!r}, '
                f'supports: {block_set(f["can_be_placed_on"])} }})')
    if t in ('minecraft:vegetation_patch', 'minecraft:waterlogged_vegetation_patch'):
        surface = direction({'floor': 'down', 'ceiling': 'up'}[f['surface']])
        return (f'Feature::VegetationPatch(VegetationPatch {{ replaceable: {block_set(f["replaceable"])}, '
                f'ground: {plant_provider(f["ground_state"])}, vegetation: Box::new({placed_feature(f["vegetation_feature"])}), '
                f'surface: {surface}, depth: {intp(f["depth"])}, extra_bottom_chance: {float(f["extra_bottom_block_chance"])!r}, '
                f'vertical_range: {f["vertical_range"]}, vegetation_chance: {float(f["vegetation_chance"])!r}, '
                f'radius: {intp(f["xz_radius"])}, extra_edge_chance: {float(f["extra_edge_column_chance"])!r}, '
                f'waterlogged: {boolean(t == "minecraft:waterlogged_vegetation_patch")} }})')
    if t == 'minecraft:root_system':
        return (f'Feature::RootSystem(RootSystem {{ tree: Box::new({placed_feature(f["feature"])}), '
                f'required_space: {f["required_vertical_space_for_tree"]}, level_test_distance: {f["level_test_distance"]}, '
                f'max_level_deviation: {f["max_level_deviation"]}, root_radius: {f["root_radius"]}, root_attempts: {f["root_placement_attempts"]}, '
                f'root_replaceable: {block_set(f["root_replaceable"])}, root_state: {plant_provider(f["root_state_provider"])}, '
                f'max_height: {f["root_column_max_height"]}, hanging_radius: {f["hanging_root_radius"]}, hanging_span: {f["hanging_roots_vertical_span"]}, '
                f'hanging_attempts: {f["hanging_root_placement_attempts"]}, hanging_state: {plant_provider(f["hanging_root_state_provider"])}, '
                f'allowed_water: {f["allowed_vertical_water_for_tree"]}, allowed_tree_position: {pred(f["allowed_tree_position"])} }})')
    if t in ('minecraft:random_selector', 'minecraft:weighted_random_selector', 'minecraft:simple_random_selector',
             'minecraft:random_boolean_selector', 'minecraft:sequence'):
        return f'Feature::Selector({selector(f, t.split(":")[1])})'
    if t == 'minecraft:netherrack_replace_blobs':
        return f'Feature::ReplaceBlobs(ReplaceBlobs {{ target: {state(f["target"])}, state: {state(f["state"])}, radius: {intp(f["radius"])} }})'
    if t == 'minecraft:delta_feature':
        return (f'Feature::Delta(Delta {{ contents: {state(f["contents"])}, rim: {state(f["rim"])}, '
                f'size: {intp(f["size"])}, rim_size: {intp(f["rim_size"])} }})')
    if t == 'minecraft:random_neighbor_spread':
        return (f'Feature::NeighborSpread(Box::new(NeighborSpread {{ block: {plant_provider(f["block"])}, '
                f'accepted_neighbors: {block_set(f["accepted_neighbors"])}, can_replace: {pred(f["can_replace"])}, '
                f'attempts: {intp(f["attempts"])}, xz_offset: {intp(f["xz_offset"])}, y_offset: {intp(f["y_offset"])} }}))')
    if t == 'minecraft:single_block_pillar':
        cap = f'Some(Box::new({placed_feature(f["cap_feature"])}))' if 'cap_feature' in f else 'None'
        can_replace = pred(f['can_replace']) if 'can_replace' in f else 'BlockPredicate::True'
        return (f'Feature::SingleBlockPillar(Box::new(SingleBlockPillar {{ block: {plant_provider(f["block"])}, '
                f'can_replace: {can_replace}, direction: {direction(f["direction"])}, '
                f'chance_to_continue: {float(f.get("chance_to_continue", 1.0))!r}, cap: {cap} }}))')
    if t == 'minecraft:projected_random_patchy_square':
        return (f'Feature::PatchySquare(PatchySquare {{ block: {plant_provider(f["block"])}, '
                f'project_through: {pred(f["project_through"])}, size: {intp(f["size"])}, '
                f'max_projection_height: {f["max_projection_height"]} }})')
    if t == 'minecraft:stepped_column_cluster':
        return (f'Feature::SteppedColumnCluster(Box::new(SteppedColumnCluster {{ block: {plant_provider(f["block"])}, '
                f'continue_through: {pred(f["continue_through"])}, can_replace: {pred(f["can_replace"])}, '
                f'cannot_place_on: {block_set(f["cannot_place_on"])}, cluster_reach: {intp(f["cluster_reach"])}, '
                f'column_count: {intp(f["column_count"])}, column_reach: {intp(f["column_reach"])}, height: {intp(f["height"])} }}))')
    if t == 'minecraft:huge_fungus':
        if f.get('planted', False):
            raise Unsupported('planted huge fungus')
        return (f'Feature::HugeFungus(Box::new(HugeFungus {{ valid_base: {state(f["valid_base_block"])}, '
                f'stem: {state(f["stem_state"])}, hat: {state(f["hat_state"])}, decor: {state(f["decor_state"])}, '
                f'replaceable_blocks: {pred(f["replaceable_blocks"])} }}))')
    if t in ('minecraft:fossil', 'minecraft:template', 'minecraft:overlay'):
        return template_feature(f, t)
    raise Unsupported(t)

ROTATIONS = {'none': 'Rotation::None', 'clockwise_90': 'Rotation::Clockwise90', '180': 'Rotation::Clockwise180',
             'counterclockwise_90': 'Rotation::Counterclockwise90'}
template_lists = []  # the inline processor lists of the template features


def template_processors(p):
    """A processor list of a template feature: a name in the data pack, or an inline list in
    the module `template_processors` of the output."""
    if p is None:
        return '&[]'
    if isinstance(p, str):
        return f'processor_list({rs(processors.full(p))})'
    procs = p['processors'] if isinstance(p, dict) else p
    name = f'FEATURE_{len(template_lists) + 1}'
    try:
        body = ', '.join(processors.processor(x) for x in procs)
    except ValueError as e:
        raise Unsupported('processor ' + str(e))
    template_lists.append(f'pub(super) static {name}: [Processor; {len(procs)}] = [{body}];')
    return f'&template_processors::{name}'


def template_entry(e):
    data, weight = (e['data'], e['weight']) if 'data' in e else (e, 1)
    rotations = ', '.join(ROTATIONS[r] for r in data.get('rotations', list(ROTATIONS)))
    return f'TemplateEntry {{ location: {rs(processors.full(data["id"]))}, rotations: vec![{rotations}], weight: {weight} }}'


def template_feature(f, t):
    if t == 'minecraft:fossil':
        fossils = ', '.join(rs(processors.full(x)) for x in f['fossil_structures'])
        overlays = ', '.join(rs(processors.full(x)) for x in f['overlay_structures'])
        return (f'Feature::Fossil(Box::new(Fossil {{ fossils: vec![{fossils}], overlays: vec![{overlays}], '
                f'fossil_processors: {template_processors(f["fossil_processors"])}, '
                f'overlay_processors: {template_processors(f["overlay_processors"])}, '
                f'max_empty_corners: {f["max_empty_corners_allowed"]} }}))')
    if t == 'minecraft:template':
        entries = ', '.join(template_entry(e) for e in f['templates'])
        return f'Feature::Template(Template {{ templates: vec![{entries}], processors: {template_processors(f.get("processors"))} }})'
    features = f['features']
    if isinstance(features, str):
        if features.startswith('#'):
            raise Unsupported('overlay tag')
        features = [features]
    return 'Feature::Overlay(vec![' + ', '.join(placed_feature(x) for x in features) + '])'


def feature_type(f):
    if isinstance(f, str):
        f = load('feature', f)
    return f['type']

biomes = sorted(os.path.basename(f)[:-5] for f in os.listdir(os.path.join(D, 'biome')))
biomes = [b for b in biomes if b in NETHER] if DIMENSION == 'nether' else [b for b in biomes if b not in NETHER | END]
lists = []
used = []
for b in biomes:
    steps = load('biome', 'minecraft:' + b)['features']
    lists.append((b, steps))
    for step in steps:
        for key in step:
            if key not in used:
                used.append(key)

out = []
supported = 0
for key in sorted(used):
    placed = load('placed_feature', key)
    try:
        body = feature(placed['feature'])
        mods = ', '.join(modifier(m) for m in placed['placement'])
        out.append(f'\t\tPlacedFeature {{\n\t\t\tkey: {rs(key)},\n\t\t\tfeature: {body},\n\t\t\tplacement: vec![{mods}],\n\t\t}},')
        supported += 1
    except Unsupported as e:
        out.append(f'\t\tunsupported({rs(key)}, {rs(feature_type(placed["feature"]))}),')

body = chr(10).join(out)
uses_pred = 'BlockPredicate::' in body
uses_hm = 'HeightmapType::' in body
uses_fluids = 'fluids(' in body
template_imports = ', '.join(n for n, used in [('Fossil', 'Feature::Fossil' in body), ('Template', 'Feature::Template' in body),
                                                ('TemplateEntry', 'TemplateEntry' in body), ('processor_list', 'processor_list(' in body)] if used)
template_use = f'use super::template::{{{template_imports}}};\n' if template_imports else ''
rotation_use = 'use crate::worldgen::structure::Rotation;\n' if 'Rotation::' in body else ''
unsupported_fn = """
fn unsupported(key: &'static str, kind: &'static str) -> PlacedFeature {
	PlacedFeature {
		key,
		feature: Feature::Unsupported(kind),
		placement: Vec::new(),
	}
}
""" if 'unsupported(' in body else ''
template_module = ''
if template_lists:
    inner = processors.statics + template_lists
    names = ', '.join(n for n in ('PosTest', 'Processor', 'Rule', 'RuleTest') if any(n + '::' in x or n + ' ' in x or n + ';' in x for x in inner))
    hm = '\tuse crate::worldgen::feature::HeightmapType;\n' if any('HeightmapType::' in x for x in inner) else ''
    template_module = ('\n/// The inline processor lists of the template features.\nmod template_processors {\n'
                       f'\tuse crate::worldgen::structure::processor::{{{names}}};\n{hm}\n'
                       + ''.join('\t' + x.replace('\n', '\n\t') + '\n' for x in inner) + '}\n')
pred_imports = ', '.join(n for n, used in [('BlockPredicate', uses_pred), ('BlockSet', True), ('Fluid', uses_fluids), ('RuleTest', True)] if used)
fluids_fn = """
fn fluids(names: &[&str]) -> Vec<Fluid> {
	names.iter().filter_map(|n| Fluid::by_name(n)).collect()
}
""" if uses_fluids else ""
# The imports of the Nether file: each name that the body uses.
NETHER_IMPORTS = [
    ('super::basalt', ['Delta', 'PatchySquare', 'ReplaceBlobs', 'SingleBlockPillar', 'SteppedColumnCluster']),
    ('super::fungus', ['HugeFungus']),
    ('super::ore', ['Ore']),
    ('super::placement', ['HeightProvider', 'IntProvider', 'Placement', 'PlacedFeature']),
    ('super::predicate', ['BlockPredicate', 'BlockSet', 'Fluid', 'HeightAnchor', 'RuleTest']),
    ('super::provider', ['PlantStateProvider']),
    ('super::simple', ['NeighborSpread', 'Spring']),
    ('super::sorter', ['BiomeFeatureList', 'FeatureSteps']),
    ('super::vegetation', ['BlockColumn', 'Selector']),
    ('super', ['Feature', 'HeightmapType']),
    ('crate::worldgen::carver', ['UniformHeight']),
    ('crate::worldgen::material', ['VerticalAnchor']),
    ('crate::worldgen::nether_biomes', ['nether_parameter_list']),
    ('sandstone::protocol::packets::packet_parts::block', ['BlockFace']),
]
ALWAYS = ('BiomeFeatureList', 'FeatureSteps', 'PlacedFeature', 'nether_parameter_list')


def write_nether():
    import re
    imports = []
    for module, names in NETHER_IMPORTS:
        names = [n for n in names if n in ALWAYS or re.search(r'\b' + n + r'\b', body)]
        if not names:
            continue
        imports.append(f'use {module}::{names[0]};' if len(names) == 1 else f'use {module}::{{{", ".join(names)}}};')
    imports.append('use std::sync::OnceLock;')
    with open(OUT, 'w', newline='\n') as w:
        w.write('''//! The features of the Nether biomes of vanilla 26.3: the feature list of each biome, and the
//! placed features. `tools/testbeds/worldgen_reference.rs check-data` compares the lists with the data
//! pack.
//!
//! A placed feature that is not ported yet is `Feature::Unsupported` with no placement. It stays in
//! the lists, because the index of each feature in its step is part of its seed.
//!
//! `testdata/features.py` writes this file from the 26.3 data pack. Change the script, not this
//! file.

''' + '\n'.join(imports) + '''

fn s(text: &str) -> i32 {
	scaffolding::instance::block::parse_state(text).unwrap_or(0)
}
''' + fluids_fn + template_module + unsupported_fn + f'''
/// The feature lists of the Nether biomes (`features` of `worldgen/biome`), in the order of the
/// biome keys.
pub const NETHER_BIOME_FEATURES: [BiomeFeatureList; {len(lists)}] = [
''')
        for b, steps in lists:
            inner = ', '.join('&[' + ', '.join(rs(k) for k in step) + ']' for step in steps)
            w.write(f'\t("minecraft:{b}", &[{inner}]),\n')
        w.write('''];

/// The placed features of the Nether biomes (made once).
pub fn nether_placed_features() -> &'static [PlacedFeature] {
	static FEATURES: OnceLock<Vec<PlacedFeature>> = OnceLock::new();
	FEATURES.get_or_init(placed_features)
}

/// The sorted features of the Nether biome source, made once. The order of the biomes is the
/// order of `possibleBiomes`: the first entry of each biome in the parameter list.
pub fn nether_feature_steps() -> &'static FeatureSteps {
	static STEPS: OnceLock<FeatureSteps> = OnceLock::new();
	STEPS.get_or_init(|| {
		let mut order: Vec<&'static str> = Vec::new();
		for (_, biome) in nether_parameter_list().values() {
			if !order.contains(biome) {
				order.push(biome);
			}
		}
		let lists: Vec<BiomeFeatureList> = order.iter().filter_map(|b| NETHER_BIOME_FEATURES.iter().find(|(name, _)| name == b).copied()).collect();
		FeatureSteps::build(&lists, |key| nether_placed_features().iter().find(|f| f.key == key))
	})
}

#[rustfmt::skip]
fn placed_features() -> Vec<PlacedFeature> {
	vec![
''')
        w.write('\n'.join(out) + '\n')
        w.write('\t]\n}\n')
    print(f'{len(lists)} biomes, {len(used)} placed features, {supported} supported', file=sys.stderr)


if DIMENSION == 'nether':
    write_nether()
    sys.exit(0)


with open(OUT, 'w', newline='\n') as w:
    w.write('''//! The features of the overworld biomes of vanilla 26.3: the feature list of each biome, and the
//! placed features. `tools/testbeds/worldgen_reference.rs check-data` compares the lists with the data
//! pack.
//!
//! A placed feature that is not ported yet is `Feature::Unsupported` with no placement. It stays in
//! the lists, because the index of each feature in its step is part of its seed.
//!
//! `testdata/features.py` writes this file from the 26.3 data pack. Change the script, not this
//! file.

use super::cave::{Geode, IceSpike};
use super::dripstone::{FloatProvider, LargeDripstone, Speleothem, SpeleothemBlocks, SpeleothemCluster};
use super::iceberg::Iceberg;
use super::lake::Lake;
use super::multiface::MultifaceGrowth;
use super::ore::Ore;
use super::placement::{HeightProvider, IntProvider, Placement, PlacedFeature};
use super::predicate::{%s};
use super::provider::{PlantStateProvider, ProviderNoise};
use super::sculk::SculkPatch;
use super::simple::{BlockBlob, Disk, Spring, StateProvider, UnderwaterMagma};
use super::sorter::{BiomeFeatureList, FeatureSteps};
%suse super::tree::{Clearance, Decorator, FallenTree, Foliage, FoliageKind, HugeMushroom, MangroveRoots, Tree, Trunk};
use super::vegetation::{BlockColumn, Selector};
use super::vegetation_patch::{RootSystem, VegetationPatch};
use super::%s;
use crate::worldgen::carver::UniformHeight;
use crate::worldgen::material::VerticalAnchor;
use crate::worldgen::noise::{NoiseParameters, Normalization};
use crate::worldgen::overworld_biomes::overworld_parameters;
%suse sandstone::protocol::packets::packet_parts::block::BlockFace;
use std::sync::OnceLock;

fn s(text: &str) -> i32 {
	scaffolding::instance::block::parse_state(text).unwrap_or(0)
}
%s%s%s
/// The feature lists of the overworld biomes (`features` of `worldgen/biome`), in the order of the
/// biome keys.
pub const OVERWORLD_BIOME_FEATURES: [BiomeFeatureList; %d] = [
''' % (pred_imports, template_use, '{Feature, HeightmapType}' if uses_hm else 'Feature', rotation_use, fluids_fn, template_module,
       unsupported_fn, len(lists)))
    for b, steps in lists:
        inner = ', '.join('&[' + ', '.join(rs(k) for k in step) + ']' for step in steps)
        w.write(f'\t("minecraft:{b}", &[{inner}]),\n')
    w.write('''];

/// The placed features of the overworld biomes (made once).
pub fn overworld_placed_features() -> &'static [PlacedFeature] {
	static FEATURES: OnceLock<Vec<PlacedFeature>> = OnceLock::new();
	FEATURES.get_or_init(placed_features)
}

/// The sorted features of the overworld biome source, made once. The order of the biomes is the
/// order of `possibleBiomes`: the first entry of each biome in the parameter list.
pub fn overworld_feature_steps() -> &'static FeatureSteps {
	static STEPS: OnceLock<FeatureSteps> = OnceLock::new();
	STEPS.get_or_init(|| {
		let mut order: Vec<&'static str> = Vec::new();
		for (_, biome) in overworld_parameters() {
			if !order.contains(&biome) {
				order.push(biome);
			}
		}
		let lists: Vec<BiomeFeatureList> = order.iter().filter_map(|b| OVERWORLD_BIOME_FEATURES.iter().find(|(name, _)| name == b).copied()).collect();
		FeatureSteps::build(&lists, |key| overworld_placed_features().iter().find(|f| f.key == key))
	})
}

#[rustfmt::skip]
fn placed_features() -> Vec<PlacedFeature> {
	vec![
''')
    w.write('\n'.join(out) + '\n')
    w.write('\t]\n}\n')
print(f'{len(lists)} biomes, {len(used)} placed features, {supported} supported', file=sys.stderr)
