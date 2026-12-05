//! The structure templates of the vanilla server jar (`data/minecraft/structure/*.nbt`).
//!
//! The templates are data of the vanilla jar, so Endstone does not include them: the server
//! operator gives the path of the vanilla server jar (or a folder with the `.nbt` files), and the
//! templates are read from there at run time. Without them, the structures that need a template
//! for their start or their pieces are not placed.
//!
//! This part reads what the structure starts need: the size of a template and its jigsaw blocks.
//! The blocks of the templates (`StructureTemplate.placeInWorld`) are milestone F7.

use anyhow::{Context, bail};
use flate2::read::GzDecoder;
use sandstone::protocol::serialization::McDeserializer;
use sandstone::protocol_types::datatypes::nbt::{NbtCompound, NbtTag};
use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use zip::ZipArchive;

/// The folder of the templates in the jar (and in a data pack).
const TEMPLATE_FOLDER: &str = "data/minecraft/structure/";

/// A jigsaw block of a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JigsawBlock {
	/// The position in the template.
	pub pos: (i32, i32, i32),
	/// The `name` of the jigsaw block entity.
	pub name: String,
}

/// The parts of a `StructureTemplate` that the starts read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureTemplate {
	/// `getSize`.
	pub size: (i32, i32, i32),
	/// The number of palettes.
	pub palettes: usize,
	/// The jigsaw blocks of the first palette.
	pub jigsaws: Vec<JigsawBlock>,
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
		let mut jigsaw_states = Vec::new();
		if let Some(NbtTag::List(first)) = palettes.first() {
			for (index, entry) in first.list.iter().enumerate() {
				if let NbtTag::Compound(state) = entry {
					let name = state.get("id").or_else(|| state.get("Name"));
					if matches!(name, Some(NbtTag::String(n)) if n == "minecraft:jigsaw") {
						jigsaw_states.push(index as i32);
					}
				}
			}
		}
		let mut jigsaws = Vec::new();
		if let Some(NbtTag::List(blocks)) = nbt.get("blocks") {
			for block in &blocks.list {
				let NbtTag::Compound(block) = block else { continue };
				let Some(NbtTag::Int(state)) = block.get("state") else { continue };
				if !jigsaw_states.contains(state) {
					continue;
				}
				let Some(pos) = int_triple(block.get("pos")) else { continue };
				let name = match block.get("nbt") {
					Some(NbtTag::Compound(data)) => match data.get("name") {
						Some(NbtTag::String(name)) => name.clone(),
						_ => String::new(),
					},
					_ => String::new(),
				};
				jigsaws.push(JigsawBlock {
					pos,
					name,
				});
			}
		}
		Ok(Self {
			size,
			palettes: palettes.len(),
			jigsaws,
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
	/// The jar (or the inner jar of the bundler) in memory.
	Jar(Mutex<ZipArchive<Cursor<Vec<u8>>>>),
	/// A folder with `<namespace path>.nbt` files: the `data/minecraft/structure` folder.
	Folder(PathBuf),
}

/// The structure templates of a vanilla server jar or of a folder. It reads each template once.
pub struct StructureTemplates {
	source: Source,
	cache: Mutex<HashMap<String, Option<Arc<StructureTemplate>>>>,
}

impl StructureTemplates {
	/// The templates of a vanilla server jar. The bundler jar of the download has the game jar
	/// inside (`META-INF/versions/...`), and this reads that one.
	pub fn from_jar(path: &Path) -> anyhow::Result<Self> {
		let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
		let mut archive = ZipArchive::new(Cursor::new(bytes)).with_context(|| format!("{} is not a jar", path.display()))?;
		if archive.by_name(&format!("{TEMPLATE_FOLDER}empty.nbt")).is_err() {
			let inner = archive.file_names().find(|n| n.starts_with("META-INF/versions/") && n.ends_with(".jar")).map(str::to_string);
			let Some(inner) = inner else {
				bail!("{} has no structure templates and no game jar", path.display());
			};
			let mut inner_bytes = Vec::new();
			archive.by_name(&inner)?.read_to_end(&mut inner_bytes)?;
			archive = ZipArchive::new(Cursor::new(inner_bytes)).with_context(|| format!("{inner} in {} is not a jar", path.display()))?;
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
				log::warn!("cannot read the structure template {id}: {e:#}");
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
