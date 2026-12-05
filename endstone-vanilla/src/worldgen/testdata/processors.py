"""The structure processors of the 26.3 data pack as Rust source, for `pools.py` and `features.py`.

`processor` gives the Rust expression of one processor. It adds the rule lists and the capped
delegates that the expression refers to as statics to `statics`, in order.
"""
import json


def full(key):
    return key if ':' in key else 'minecraft:' + key


def rs(s):
    return json.dumps(s)


def state(value):
    if isinstance(value, str):
        return full(value)
    name = full(value.get('Name') or value['id'])
    props = value.get('Properties') or value.get('properties') or {}
    if props:
        name += '[' + ','.join(f'{k}={v}' for k, v in sorted(props.items())) + ']'
    return name


def rule_test(t):
    kind = t['predicate_type']
    if kind == 'minecraft:always_true':
        return 'RuleTest::AlwaysTrue'
    if kind == 'minecraft:block_match':
        return f'RuleTest::Block({rs(full(t["block"]))})'
    if kind == 'minecraft:blockstate_match':
        return f'RuleTest::State({rs(state(t["block_state"]))})'
    if kind == 'minecraft:tag_match':
        return f'RuleTest::Tag({rs(full(t["tag"]))})'
    if kind == 'minecraft:random_block_match':
        return f'RuleTest::RandomBlock({rs(full(t["block"]))}, {float(t["probability"])!r})'
    if kind == 'minecraft:random_blockstate_match':
        return f'RuleTest::RandomState({rs(state(t["block_state"]))}, {float(t["probability"])!r})'
    raise ValueError(kind)


def pos_test(t):
    if t is None or t['predicate_type'] == 'minecraft:always_true':
        return 'PosTest::AlwaysTrue'
    args = f'min_chance: {float(t.get("min_chance", 0))!r}, max_chance: {float(t.get("max_chance", 0))!r}, min_dist: {int(t.get("min_dist", 0))}, max_dist: {int(t.get("max_dist", 0))}'
    if t['predicate_type'] == 'minecraft:linear_pos':
        return f'PosTest::Linear {{ {args} }}'
    if t['predicate_type'] == 'minecraft:axis_aligned_linear_pos':
        axis = t.get('axis', 'y')
        return f"PosTest::AxisAligned {{ {args}, axis: '{axis}' }}"
    raise ValueError(t['predicate_type'])


statics = []  # extra statics (rule lists and capped delegates)
counter = [0]


def processor(p):
    kind = p['processor_type']
    if kind == 'minecraft:rule':
        counter[0] += 1
        name = f'RULES_{counter[0]}'
        rules = []
        for r in p['rules']:
            modifier = r.get('block_entity_modifier') or {}
            loot = f'Some({rs(full(modifier["loot_table"]))})' if modifier.get('type') == 'minecraft:append_loot' else 'None'
            rules.append(
                f'Rule {{ input: {rule_test(r["input_predicate"])}, location: {rule_test(r["location_predicate"])}, '
                f'position: {pos_test(r.get("position_predicate"))}, output: {rs(state(r["output_state"]))}, append_loot: {loot} }}'
            )
        statics.append(f'static {name}: [Rule; {len(rules)}] = [\n\t' + ',\n\t'.join(rules) + ',\n];')
        return f'Processor::Rule(&{name})'
    if kind == 'minecraft:block_rot':
        tag = p.get('rottable_blocks')
        tag = f'Some({rs(full(tag[1:]))})' if isinstance(tag, str) and tag.startswith('#') else 'None'
        return f'Processor::Rot {{ tag: {tag}, integrity: {float(p["integrity"])!r} }}'
    if kind == 'minecraft:block_ignore':
        names = ', '.join(rs(state(b).split('[')[0]) for b in p['blocks'])
        return f'Processor::Ignore(&[{names}])'
    if kind == 'minecraft:gravity':
        hm = {'WORLD_SURFACE_WG': 'WorldSurfaceWg', 'OCEAN_FLOOR_WG': 'OceanFloorWg', 'WORLD_SURFACE': 'WorldSurface', 'OCEAN_FLOOR': 'OceanFloor', 'MOTION_BLOCKING': 'MotionBlocking', 'MOTION_BLOCKING_NO_LEAVES': 'MotionBlockingNoLeaves'}[p.get('heightmap', 'WORLD_SURFACE_WG')]
        return f'Processor::Gravity {{ heightmap: HeightmapType::{hm}, offset: {int(p.get("offset", 0))} }}'
    if kind == 'minecraft:protected_blocks':
        return f'Processor::Protected({rs(full(p["value"][1:]))})'
    if kind == 'minecraft:capped':
        counter[0] += 1
        name = f'DELEGATE_{counter[0]}'
        statics.append(f'static {name}: Processor = {processor(p["delegate"])};')
        limit = p['limit']
        if isinstance(limit, int):
            lo, hi = limit, limit
        elif limit['type'] == 'minecraft:uniform':
            lo, hi = limit['min_inclusive'], limit['max_inclusive']
        elif limit['type'] == 'minecraft:constant':
            lo, hi = limit['value'], limit['value']
        else:
            raise ValueError(limit)
        return f'Processor::Capped {{ delegate: &{name}, min: {lo}, max: {hi} }}'
    if kind == 'minecraft:jigsaw_replacement':
        return 'Processor::JigsawReplacement'
    if kind == 'minecraft:nop':
        return 'Processor::Nop'
    if kind == 'minecraft:block_age':
        return f'Processor::Age({float(p["mossiness"])!r})'
    if kind == 'minecraft:blackstone_replace':
        return 'Processor::Blackstone'
    if kind == 'minecraft:lava_submerged_block':
        return 'Processor::LavaSubmerged'
    raise ValueError(kind)
