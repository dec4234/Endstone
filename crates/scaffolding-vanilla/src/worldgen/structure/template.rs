//! The structure templates of vanilla 26.3 (`data/minecraft/structure/*.nbt`).
//!
//! The templates are Mojang data, so the repository does not include them. The build script of
//! this crate gets the 26.3 server jar (it checks the SHA-1), and puts all 1,511 templates in the
//! binary (the `.nbt` files with no change, at their paths in the jar). See `build.rs` for the
//! jar sources and the options. `StructureTemplates::vanilla` reads them, and the vanilla
//! generators use them by default, so no jar is necessary at run time. A server can also read
//! the templates of a jar or a folder (`from_jar`, `from_folder`), for example to use changed
//! templates.
//!
//! A template has its size, its palettes (the blocks in the order of `buildInfoList`), and the
//! jigsaw blocks of the first palette. `processor` places a template (`placeInWorld`).

use anyhow::{Context, bail};
use flate2::read::GzDecoder;
use sandstone::protocol::game::world::block_states::AIR;
use sandstone::protocol::serialization::McDeserializer;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use scaffolding_core::instance::block::{block_info, parse_state, with_property};
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use zip::ZipArchive;

/// The folder of the templates in the jar (and in a data pack).
pub const TEMPLATE_FOLDER: &str = "data/minecraft/structure/";

/// The template bundle of the build script: a zip file with the `.nbt` files of the 26.3 jar, at
/// their paths in the jar. It is empty with `SCAFFOLDING_SKIP_TEMPLATES=1`.
static BUNDLE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/structure_templates.zip"));

/// A block of a template (`StructureBlockInfo`): the position in the template, the state, and the
/// block entity data.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockInfo {
	pub pos: (i32, i32, i32),
	pub state: i32,
	pub nbt: Option<Arc<NbtCompound>>,
}

/// A jigsaw block of a template (`JigsawBlockInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JigsawBlock {
	/// The position in the template.
	pub pos: (i32, i32, i32),
	/// The `name` of the jigsaw block entity.
	pub name: String,
	/// `target`: the name of the jigsaw to connect to.
	pub target: String,
	/// `pool`: the template pool of the child.
	pub pool: String,
	/// `final_state`: the state that replaces the jigsaw.
	pub final_state: String,
	/// The joint type is rollable (else aligned).
	pub rollable: bool,
	pub placement_priority: i32,
	pub selection_priority: i32,
	/// The `orientation` of the jigsaw state (front and top, for example `north_up`).
	pub orientation: String,
}

/// A `StructureTemplate`.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureTemplate {
	/// `getSize`.
	pub size: (i32, i32, i32),
	/// The blocks of each palette, in the order of `buildInfoList`: the full blocks, then the
	/// other blocks, then the blocks with data, each by Y, X, and Z.
	pub blocks: Vec<Vec<BlockInfo>>,
	/// The number of palettes.
	pub palettes: usize,
	/// The jigsaw blocks of the first palette, in the order of the palette.
	pub jigsaws: Vec<JigsawBlock>,
	/// The jigsaw blocks of each palette.
	pub palette_jigsaws: Vec<Vec<JigsawBlock>>,
	/// The entities (`entityInfoList`).
	pub entities: Vec<EntityInfo>,
}

/// An entity of a template (`StructureEntityInfo`).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityInfo {
	/// The exact position in the template.
	pub pos: (f64, f64, f64),
	/// The block of the entity in the template.
	pub block_pos: (i32, i32, i32),
	/// The entity data, with its `id`.
	pub nbt: Arc<NbtCompound>,
}

/// The block names that the data fixers of the vanilla jar rename for its older templates.
const RENAMED: [(&str, &str); 3] = [
	("minecraft:grass", "minecraft:short_grass"),
	("minecraft:chain", "minecraft:iron_chain"),
	("minecraft:grass_path", "minecraft:dirt_path"),
];

/// `NbtUtils.readBlockState`: the state of a palette entry. A property or a value that the block
/// does not have is ignored, and an unknown block is air.
fn read_state(entry: &NbtCompound) -> i32 {
	let name = match entry.get("Name").or_else(|| entry.get("id")) {
		Some(NbtTag::String(n)) => n.clone(),
		_ => return AIR,
	};
	let name = RENAMED.iter().find(|(old, _)| *old == name).map_or(name.clone(), |(_, new)| (*new).to_string());
	let Some(mut state) = parse_state(&name) else {
		log::warn!("unknown block {name} in a structure template");
		return AIR;
	};
	if let Some(NbtTag::Compound(properties)) = entry.get("Properties").or_else(|| entry.get("properties")) {
		for (key, value) in properties.iter() {
			if let NbtTag::String(value) = value {
				state = with_property(state, key, value).unwrap_or(state);
			}
		}
	}
	state
}

/// True if the block is in the first list of `buildInfoList`: no dynamic shape and a full
/// collision box.
fn is_full_block(state: i32) -> bool {
	block_info(state).is_some_and(|b| !b.dynamic_shape) && scaffolding_core::instance::placement::is_full_block(state)
}

fn string(nbt: &NbtCompound, key: &str, default: &str) -> String {
	match nbt.get(key) {
		Some(NbtTag::String(s)) => s.clone(),
		_ => default.to_string(),
	}
}

fn int(nbt: &NbtCompound, key: &str, default: i32) -> i32 {
	match nbt.get(key) {
		Some(NbtTag::Int(i)) => *i,
		_ => default,
	}
}

impl StructureTemplate {
	/// Read a template from its NBT (the uncompressed root compound).
	pub fn from_nbt(nbt: &NbtCompound) -> anyhow::Result<Self> {
		let size = int_triple(nbt.get("size")).context("the template has no size")?;
		let palettes: Vec<&NbtTag> = match (nbt.get("palettes"), nbt.get("palette")) {
			(Some(NbtTag::List(list)), _) => list.list.iter().collect(),
			(None, Some(palette)) => vec![palette],
			_ => bail!("the template has no palette"),
		};
		let mut blocks = Vec::with_capacity(palettes.len());
		for palette in &palettes {
			let states: Vec<i32> = match palette {
				NbtTag::List(list) => list
					.list
					.iter()
					.map(|entry| match entry {
						NbtTag::Compound(c) => read_state(c),
						_ => AIR,
					})
					.collect(),
				_ => Vec::new(),
			};
			let (mut full, mut other, mut data) = (Vec::new(), Vec::new(), Vec::new());
			if let Some(NbtTag::List(list)) = nbt.get("blocks") {
				for block in &list.list {
					let NbtTag::Compound(block) = block else { continue };
					let Some(pos) = int_triple(block.get("pos")) else { continue };
					let index = int(block, "state", 0);
					let state = usize::try_from(index).ok().and_then(|i| states.get(i)).copied().unwrap_or(AIR);
					let block_nbt = match block.get("nbt") {
						Some(NbtTag::Compound(c)) => Some(Arc::new(c.clone())),
						_ => None,
					};
					let info = BlockInfo {
						pos,
						state,
						nbt: block_nbt,
					};
					if info.nbt.is_some() {
						data.push(info);
					} else if is_full_block(state) {
						full.push(info);
					} else {
						other.push(info);
					}
				}
			}
			for list in [&mut full, &mut other, &mut data] {
				list.sort_by_key(|b| (b.pos.1, b.pos.0, b.pos.2));
			}
			full.extend(other);
			full.extend(data);
			blocks.push(full);
		}
		let jigsaw = scaffolding_core::instance::block::default_state("minecraft:jigsaw");
		let palette_jigsaws: Vec<Vec<JigsawBlock>> = blocks
			.iter()
			.map(|palette| {
				palette
					.iter()
					.filter(|b| block_info(b.state).map(|i| i.default_id) == jigsaw)
					.map(|b| {
						let empty = NbtCompound::new_no_name();
						let data = b.nbt.as_deref().unwrap_or(&empty);
						let orientation = scaffolding_core::instance::block::property(b.state, "orientation").unwrap_or("north_up").to_string();
						let front = orientation.split('_').next().unwrap_or("north");
						let rollable = match data.get("joint") {
							Some(NbtTag::String(j)) => j == "rollable",
							_ => front == "up" || front == "down",
						};
						JigsawBlock {
							pos: b.pos,
							name: string(data, "name", "minecraft:empty"),
							target: string(data, "target", "minecraft:empty"),
							pool: string(data, "pool", "minecraft:empty"),
							final_state: string(data, "final_state", "minecraft:air"),
							rollable,
							placement_priority: int(data, "placement_priority", 0),
							selection_priority: int(data, "selection_priority", 0),
							orientation,
						}
					})
					.collect()
			})
			.collect();
		let mut entities = Vec::new();
		if let Some(NbtTag::List(list)) = nbt.get("entities") {
			for entity in &list.list {
				let NbtTag::Compound(entity) = entity else { continue };
				let (Some(pos), Some(block_pos), Some(NbtTag::Compound(data))) = (double_triple(entity.get("pos")), int_triple(entity.get("blockPos")), entity.get("nbt")) else {
					continue;
				};
				entities.push(EntityInfo {
					pos,
					block_pos,
					nbt: Arc::new(data.clone()),
				});
			}
		}
		Ok(Self {
			size,
			entities,
			palettes: blocks.len(),
			blocks,
			jigsaws: palette_jigsaws.first().cloned().unwrap_or_default(),
			palette_jigsaws,
		})
	}

	/// Read a template from a gzip file's bytes.
	pub fn from_gzip(bytes: &[u8]) -> anyhow::Result<Self> {
		let mut raw = Vec::new();
		GzDecoder::new(bytes).read_to_end(&mut raw)?;
		let mut deserializer = McDeserializer::new(&raw);
		let nbt = NbtCompound::from_root(&mut deserializer).map_err(|e| anyhow::anyhow!("invalid template NBT: {e}"))?;
		Self::from_nbt(&nbt)
	}
}

/// A list of three doubles (an exact position).
pub(crate) fn double_triple(tag: Option<&NbtTag>) -> Option<(f64, f64, f64)> {
	match tag? {
		NbtTag::List(list) => match list.list.as_slice() {
			[NbtTag::Double(x), NbtTag::Double(y), NbtTag::Double(z)] => Some((*x, *y, *z)),
			_ => None,
		},
		_ => None,
	}
}

/// A list of three ints (a position or a size).
fn int_triple(tag: Option<&NbtTag>) -> Option<(i32, i32, i32)> {
	match tag? {
		NbtTag::List(list) => match list.list.as_slice() {
			[NbtTag::Int(x), NbtTag::Int(y), NbtTag::Int(z)] => Some((*x, *y, *z)),
			_ => None,
		},
		NbtTag::IntArray(array) => {
			let values: Vec<i32> = array.clone().into_iter().collect();
			match values.as_slice() {
				[x, y, z] => Some((*x, *y, *z)),
				_ => None,
			}
		}
		_ => None,
	}
}

enum Source {
	/// The jar (or the inner jar of the bundler, or the bundle of Scaffolding) in memory.
	Jar(Mutex<ZipArchive<Cursor<Cow<'static, [u8]>>>>),
	/// A folder with `<namespace path>.nbt` files: the `data/minecraft/structure` folder.
	Folder(PathBuf),
}

/// The structure templates of a vanilla server jar or of a folder. It reads each template once.
pub struct StructureTemplates {
	source: Source,
	cache: Mutex<HashMap<String, Option<Arc<StructureTemplate>>>>,
}

impl StructureTemplates {
	/// The vanilla 26.3 templates that the build script put in the binary. All callers share one
	/// instance (and its cache). `None` if the build has no templates (`SCAFFOLDING_SKIP_TEMPLATES`).
	pub fn vanilla() -> Option<Arc<Self>> {
		static VANILLA: OnceLock<Option<Arc<StructureTemplates>>> = OnceLock::new();
		VANILLA
			.get_or_init(|| match Self::from_zip_bytes(Cow::Borrowed(BUNDLE)) {
				Ok(templates) if templates.ids().is_empty() => {
					log::warn!("this build has no structure templates (SCAFFOLDING_SKIP_TEMPLATES): villages, mansions, and other template structures do not generate");
					None
				}
				Ok(templates) => Some(Arc::new(templates)),
				Err(e) => {
					log::error!("cannot read the built-in structure templates: {e:#}");
					None
				}
			})
			.clone()
	}

	/// The templates of a zip file in memory with the templates at their paths in the jar.
	fn from_zip_bytes(bytes: Cow<'static, [u8]>) -> anyhow::Result<Self> {
		let archive = ZipArchive::new(Cursor::new(bytes)).context("the template bundle is not a zip file")?;
		Ok(Self {
			source: Source::Jar(Mutex::new(archive)),
			cache: Mutex::new(HashMap::new()),
		})
	}

	/// The IDs of all templates in the source (`minecraft:<path>`), sorted. A folder source
	/// gives no IDs.
	pub fn ids(&self) -> Vec<String> {
		let mut ids: Vec<String> = match &self.source {
			Source::Jar(archive) => archive
				.lock()
				.unwrap_or_else(|e| e.into_inner())
				.file_names()
				.filter_map(|n| n.strip_prefix(TEMPLATE_FOLDER)?.strip_suffix(".nbt"))
				.map(|path| format!("minecraft:{path}"))
				.collect(),
			Source::Folder(_) => Vec::new(),
		};
		ids.sort();
		ids
	}

	/// The templates of a vanilla server jar. The bundler jar of the download has the game jar
	/// inside (`META-INF/versions/...`), and this reads that one.
	pub fn from_jar(path: &Path) -> anyhow::Result<Self> {
		let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
		let mut archive = ZipArchive::new(Cursor::new(Cow::Owned(bytes))).with_context(|| format!("{} is not a jar", path.display()))?;
		if archive.by_name(&format!("{TEMPLATE_FOLDER}empty.nbt")).is_err() {
			let inner = archive.file_names().find(|n| n.starts_with("META-INF/versions/") && n.ends_with(".jar")).map(str::to_string);
			let Some(inner) = inner else {
				bail!("{} has no structure templates and no game jar", path.display());
			};
			let mut inner_bytes = Vec::new();
			archive.by_name(&inner)?.read_to_end(&mut inner_bytes)?;
			archive = ZipArchive::new(Cursor::new(Cow::Owned(inner_bytes))).with_context(|| format!("{inner} in {} is not a jar", path.display()))?;
		}
		Ok(Self {
			source: Source::Jar(Mutex::new(archive)),
			cache: Mutex::new(HashMap::new()),
		})
	}

	/// The templates of a folder: the `data/minecraft/structure` folder of an extracted jar.
	pub fn from_folder(path: &Path) -> Self {
		Self {
			source: Source::Folder(path.to_path_buf()),
			cache: Mutex::new(HashMap::new()),
		}
	}

	/// The template with this ID (`minecraft:village/plains/houses/plains_small_house_1`), or
	/// `None` if there is no such template or it cannot be read.
	pub fn get(&self, id: &str) -> Option<Arc<StructureTemplate>> {
		if let Some(cached) = self.cache.lock().unwrap_or_else(|e| e.into_inner()).get(id) {
			return cached.clone();
		}
		let template = match self.read(id) {
			Ok(t) => Some(Arc::new(t)),
			Err(e) => {
				log::debug!("cannot read the structure template {id}: {e:#}");
				None
			}
		};
		self.cache.lock().unwrap_or_else(|e| e.into_inner()).insert(id.to_string(), template.clone());
		template
	}

	fn read(&self, id: &str) -> anyhow::Result<StructureTemplate> {
		let path = id.strip_prefix("minecraft:").unwrap_or(id);
		if path.contains("..") || path.contains(':') {
			bail!("not a vanilla template ID");
		}
		let bytes = match &self.source {
			Source::Jar(archive) => {
				let mut archive = archive.lock().unwrap_or_else(|e| e.into_inner());
				let mut file = archive.by_name(&format!("{TEMPLATE_FOLDER}{path}.nbt")).with_context(|| format!("no file for {id}"))?;
				let mut bytes = Vec::new();
				file.read_to_end(&mut bytes)?;
				bytes
			}
			Source::Folder(folder) => std::fs::read(folder.join(format!("{path}.nbt"))).with_context(|| format!("no file for {id}"))?,
		};
		StructureTemplate::from_gzip(&bytes)
	}
}
