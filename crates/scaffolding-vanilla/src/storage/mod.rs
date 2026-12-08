//! Save data on disk. The folder layout is the same as a vanilla 26.x world:
//!
//! ```text
//! <level_name>/
//!   level.dat                               spawn, time, seed (gzip NBT)
//!   session.lock                            locked while a server uses the level
//!   dimensions/<namespace>/<path>/region/   the region files of each dimension (Anvil)
//!   players/data/<uuid>.dat                 player data (gzip NBT)
//!   data/minecraft/maps/<id>.dat            maps, and last_id.dat (see `crate::maps`)
//! ```

pub mod anvil;
pub mod level_dat;
pub mod player_data;

use crate::storage::player_data::PlayerDataStorage;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use sandstone::protocol::serialization::{McDeserializer, McSerialize, McSerializer};
use sandstone::protocol_types::datatypes::nbt::NbtCompound;
use scaffolding_core::instance::dimension::DimensionKey;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// The names that a level folder can have at its top. `LevelStorage::delete` deletes a folder
/// only if all its entries have one of these names: the current layout, the files that a save
/// makes for a short time, and the layout of older vanilla versions.
const LEVEL_ENTRIES: &[&str] = &[
	"level.dat",
	"level.dat_old",
	"level.dat.tmp",
	"session.lock",
	"dimensions",
	"players",
	"data",
	"datapacks",
	"generated",
	"icon.png",
	"region",
	"entities",
	"poi",
	"DIM-1",
	"DIM1",
	"playerdata",
	"advancements",
	"stats",
];

/// The save folder of one server (vanilla: the `level-name` folder).
#[derive(Debug, Clone)]
pub struct LevelStorage {
	root: PathBuf,
}

impl LevelStorage {
	pub fn new(root: impl Into<PathBuf>) -> Self {
		Self {
			root: root.into(),
		}
	}

	pub fn root(&self) -> &Path {
		&self.root
	}

	/// The folder of one dimension, for example `world/dimensions/minecraft/the_nether`.
	pub fn dimension_dir(&self, key: &DimensionKey) -> PathBuf {
		self.root.join("dimensions").join(key.namespace()).join(key.path())
	}

	/// The region file folder of one dimension.
	pub fn region_dir(&self, key: &DimensionKey) -> PathBuf {
		self.dimension_dir(key).join("region")
	}

	pub fn level_dat(&self) -> PathBuf {
		self.root.join("level.dat")
	}

	pub fn player_data(&self) -> PlayerDataStorage {
		PlayerDataStorage::new(self.root.join("players").join("data"))
	}

	/// Delete the level folder and all its contents. Returns `Ok(false)` if the folder does not
	/// exist.
	///
	/// To prevent the deletion of other data, this deletes nothing and gives an error if:
	/// - the path does not end in a folder name (for example `""`, `.`, `..` or a drive root),
	/// - the path is a file or a symbolic link,
	/// - the folder is the current folder, a parent of it, or a filesystem root,
	/// - an entry at the top of the folder does not have a level name (see `LEVEL_ENTRIES`),
	/// - a server holds the `session.lock` of the level.
	///
	/// The deletion does not follow symbolic links in the folder: it deletes the links and not
	/// the files that they point to. A server must not use the level while it is deleted.
	pub fn delete(&self) -> anyhow::Result<bool> {
		let root = &self.root;
		if !matches!(root.components().next_back(), Some(Component::Normal(_))) {
			anyhow::bail!("{} is not the path of a level folder", root.display());
		}
		let metadata = match std::fs::symlink_metadata(root) {
			Ok(metadata) => metadata,
			Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
			Err(e) => return Err(anyhow::anyhow!("{}: {e}", root.display())),
		};
		if metadata.file_type().is_symlink() || is_reparse_point(&metadata) {
			anyhow::bail!("{} is a link, so it is not deleted", root.display());
		}
		if !metadata.is_dir() {
			anyhow::bail!("{} is not a folder", root.display());
		}
		let canonical = std::fs::canonicalize(root)?;
		let current = std::env::current_dir()?;
		check_not_ancestor(&canonical, &std::fs::canonicalize(current)?)?;

		let mut unknown = Vec::new();
		for entry in std::fs::read_dir(root)? {
			let name = entry?.file_name();
			if !name.to_str().is_some_and(|n| LEVEL_ENTRIES.contains(&n)) {
				unknown.push(name.to_string_lossy().into_owned());
			}
		}
		if !unknown.is_empty() {
			unknown.sort();
			anyhow::bail!("{} is not deleted, because it has entries that are not part of a level: {}", root.display(), unknown.join(", "));
		}
		check_unlocked(root)?;
		std::fs::remove_dir_all(root).map_err(|e| anyhow::anyhow!("cannot delete {}: {e}", root.display()))?;
		Ok(true)
	}
}

/// Gives an error if `folder` is a filesystem root, or is `current` or a parent of it. Both paths
/// must be canonical.
fn check_not_ancestor(folder: &Path, current: &Path) -> anyhow::Result<()> {
	if folder.parent().is_none() {
		anyhow::bail!("{} is a filesystem root", folder.display());
	}
	if current.starts_with(folder) {
		anyhow::bail!("{} contains the current folder {}", folder.display(), current.display());
	}
	Ok(())
}

/// Gives an error if a server holds the session lock of the level in `root`.
fn check_unlocked(root: &Path) -> anyhow::Result<()> {
	let path = root.join("session.lock");
	let file = match std::fs::OpenOptions::new().read(true).write(true).open(&path) {
		Ok(file) => file,
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
		Err(e) => return Err(anyhow::anyhow!("{}: {e}", path.display())),
	};
	file.try_lock().map_err(|e| anyhow::anyhow!("{} is locked, so a server uses this level ({e})", path.display()))?;
	// Dropping the file releases the lock and closes the file, so that it can be deleted.
	Ok(())
}

/// True for a Windows reparse point, for example a directory junction. `symlink_metadata` does
/// not report a junction as a symbolic link.
#[cfg(windows)]
fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
	use std::os::windows::fs::MetadataExt;
	const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
	metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_metadata: &std::fs::Metadata) -> bool {
	false
}

/// Read a gzip file that holds one named root NBT compound.
pub fn read_nbt_file(path: &Path) -> anyhow::Result<NbtCompound> {
	let mut bytes = Vec::new();
	GzDecoder::new(std::fs::File::open(path)?).read_to_end(&mut bytes)?;
	let mut deserializer = McDeserializer::new(&bytes);
	NbtCompound::from_root(&mut deserializer).map_err(|e| anyhow::anyhow!("{}: invalid NBT: {e}", path.display()))
}

/// Write one named root NBT compound to a gzip file, the same as vanilla:
/// write `<name>.tmp`, move the old file to `<name>_old`, then move the new file into its place.
/// If the program stops in the middle, one complete copy stays on disk.
pub fn write_nbt_file(path: &Path, nbt: &NbtCompound) -> anyhow::Result<()> {
	let mut named = nbt.clone();
	if named.root_name.is_none() {
		named.root_name = Some(String::new());
	}
	let mut serializer = McSerializer::new();
	named.mc_serialize(&mut serializer).map_err(|e| anyhow::anyhow!("cannot serialize NBT: {e}"))?;

	if let Some(dir) = path.parent() {
		std::fs::create_dir_all(dir)?;
	}
	let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("data");
	let tmp = path.with_file_name(format!("{file_name}.tmp"));
	let old = path.with_file_name(format!("{file_name}_old"));

	let mut encoder = GzEncoder::new(std::fs::File::create(&tmp)?, Compression::default());
	encoder.write_all(&serializer.output)?;
	encoder.finish()?.sync_all()?;

	if path.exists() {
		std::fs::rename(path, &old)?;
	}
	std::fs::rename(&tmp, path)?;
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::storage::level_dat::SessionLock;

	/// A new empty folder for one test. Each test uses its own folder, because tests run in
	/// parallel.
	fn test_dir(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("scaffolding-delete-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		dir
	}

	fn write(path: &Path, text: &str) {
		std::fs::create_dir_all(path.parent().unwrap()).unwrap();
		std::fs::write(path, text).unwrap();
	}

	fn read(path: &Path) -> String {
		std::fs::read_to_string(path).unwrap()
	}

	/// A level with the files of each part of the layout.
	fn make_level(root: &Path) {
		write(&root.join("level.dat"), "level");
		write(&root.join("level.dat_old"), "old level");
		write(&root.join("dimensions/minecraft/overworld/region/r.0.0.mca"), "region");
		write(&root.join("dimensions/minecraft/the_nether/region/r.-1.0.mca"), "region");
		write(&root.join("players/data/00000000-0000-0000-0000-000000000000.dat"), "player");
	}

	#[test]
	fn deletes_the_level_and_nothing_next_to_it() {
		let dir = test_dir("siblings");
		let root = dir.join("world");
		make_level(&root);
		drop(SessionLock::acquire(&root).unwrap());
		// Names that start with the name of the level, and a file next to it.
		write(&dir.join("world2/level.dat"), "other level");
		write(&dir.join("world_nether/region/r.0.0.mca"), "other region");
		write(&dir.join("world.txt"), "notes");
		write(&dir.join("level.dat"), "parent level");

		assert!(LevelStorage::new(&root).delete().unwrap());
		assert!(!root.exists());
		assert_eq!(read(&dir.join("world2/level.dat")), "other level");
		assert_eq!(read(&dir.join("world_nether/region/r.0.0.mca")), "other region");
		assert_eq!(read(&dir.join("world.txt")), "notes");
		assert_eq!(read(&dir.join("level.dat")), "parent level");
		assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4, "the parent folder has only its own entries");
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn a_missing_folder_is_not_an_error() {
		let dir = test_dir("missing");
		write(&dir.join("keep.txt"), "keep");
		let storage = LevelStorage::new(dir.join("world"));
		assert!(!storage.delete().unwrap());
		make_level(storage.root());
		assert!(storage.delete().unwrap());
		assert!(!storage.delete().unwrap(), "the second delete finds nothing");
		assert_eq!(read(&dir.join("keep.txt")), "keep");
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn deletes_an_empty_folder() {
		let dir = test_dir("empty");
		let root = dir.join("world");
		std::fs::create_dir(&root).unwrap();
		assert!(LevelStorage::new(&root).delete().unwrap());
		assert!(!root.exists());
		assert!(dir.exists());
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn a_folder_with_other_entries_is_not_deleted() {
		let dir = test_dir("unknown");
		let root = dir.join("world");
		make_level(&root);
		write(&root.join("notes.txt"), "notes");
		std::fs::create_dir(root.join("src")).unwrap();

		let error = LevelStorage::new(&root).delete().unwrap_err().to_string();
		assert!(error.contains("notes.txt, src"), "{error}");
		assert_eq!(read(&root.join("notes.txt")), "notes");
		assert_eq!(read(&root.join("level.dat")), "level");
		assert_eq!(read(&root.join("dimensions/minecraft/overworld/region/r.0.0.mca")), "region");
		assert!(root.join("src").is_dir());
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn names_are_compared_exactly() {
		let dir = test_dir("case");
		let root = dir.join("world");
		make_level(&root);
		write(&root.join("Level.DAT.bak"), "backup");
		write(&root.join("region.old"), "old");
		assert!(LevelStorage::new(&root).delete().is_err());
		assert_eq!(read(&root.join("Level.DAT.bak")), "backup");
		assert_eq!(read(&root.join("level.dat")), "level");
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn a_file_is_not_deleted() {
		let dir = test_dir("file");
		let path = dir.join("level.dat");
		write(&path, "level");
		assert!(LevelStorage::new(&path).delete().is_err());
		assert_eq!(read(&path), "level");
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn paths_without_a_folder_name_are_refused() {
		let mut paths = vec![
			PathBuf::new(),
			PathBuf::from("."),
			PathBuf::from(".."),
			PathBuf::from("world/.."),
			PathBuf::from("/"),
			std::env::temp_dir().join(".."),
		];
		if cfg!(windows) {
			paths.extend([PathBuf::from("C:\\"), PathBuf::from("\\")]);
		}
		for path in paths {
			let error = LevelStorage::new(&path).delete().unwrap_err().to_string();
			assert!(error.contains("is not the path of a level folder"), "{}: {error}", path.display());
		}
	}

	#[test]
	fn the_current_folder_and_its_parents_are_refused() {
		let dir = test_dir("ancestor");
		let inner = dir.join("a").join("b");
		std::fs::create_dir_all(&inner).unwrap();
		let dir = std::fs::canonicalize(&dir).unwrap();
		let inner = std::fs::canonicalize(&inner).unwrap();
		assert!(check_not_ancestor(&inner, &inner).is_err(), "the current folder");
		assert!(check_not_ancestor(&dir, &inner).is_err(), "a parent of the current folder");
		assert!(check_not_ancestor(&dir.join("a"), &inner).is_err());
		assert!(check_not_ancestor(&inner, &dir).is_ok(), "a folder in the current folder");
		assert!(check_not_ancestor(&dir.join("ab"), &dir.join("a")).is_ok(), "a name that starts with the same text");
		let filesystem_root = dir.ancestors().last().unwrap();
		assert!(check_not_ancestor(filesystem_root, &inner).is_err());
		assert!(check_not_ancestor(filesystem_root, filesystem_root).is_err());
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn the_real_current_folder_is_refused() {
		let current = std::env::current_dir().unwrap();
		assert!(LevelStorage::new(&current).delete().is_err());
		assert!(current.join("Cargo.toml").exists());
	}

	#[test]
	fn a_locked_level_is_not_deleted() {
		let dir = test_dir("locked");
		let root = dir.join("world");
		make_level(&root);
		let lock = SessionLock::acquire(&root).unwrap();
		let error = LevelStorage::new(&root).delete().unwrap_err().to_string();
		assert!(error.contains("is locked"), "{error}");
		assert_eq!(read(&root.join("level.dat")), "level");
		assert_eq!(read(&root.join("dimensions/minecraft/overworld/region/r.0.0.mca")), "region");

		drop(lock);
		assert!(LevelStorage::new(&root).delete().unwrap());
		assert!(!root.exists());
		std::fs::remove_dir_all(&dir).unwrap();
	}

	/// Make a link to a folder: a symbolic link, or on Windows a directory junction if the system
	/// does not allow symbolic links (no privilege and no Developer Mode). Returns false if no
	/// link is possible, and then the test does nothing.
	fn symlink_dir(target: &Path, link: &Path) -> bool {
		#[cfg(windows)]
		let result = std::os::windows::fs::symlink_dir(target, link).or_else(|e| {
			let status = std::process::Command::new("cmd")
				.arg("/C")
				.arg("mklink")
				.arg("/J")
				.arg(link)
				.arg(target)
				.stdout(std::process::Stdio::null())
				.status()?;
			if status.success() {
				Ok(())
			} else {
				Err(e)
			}
		});
		#[cfg(unix)]
		let result = std::os::unix::fs::symlink(target, link);
		match result {
			Ok(()) => true,
			Err(e) => {
				eprintln!("Cannot make a link, so this test does nothing: {e}");
				false
			}
		}
	}

	#[test]
	fn links_in_the_level_are_not_followed() {
		let dir = test_dir("inner-link");
		let outside = dir.join("outside");
		write(&outside.join("pack/data.json"), "data");
		let root = dir.join("world");
		make_level(&root);
		if !symlink_dir(&outside, &root.join("datapacks")) {
			std::fs::remove_dir_all(&dir).unwrap();
			return;
		}
		assert!(LevelStorage::new(&root).delete().unwrap());
		assert!(!root.exists());
		assert_eq!(read(&outside.join("pack/data.json")), "data");
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn a_link_to_a_level_is_not_deleted() {
		let dir = test_dir("root-link");
		let target = dir.join("real_world");
		make_level(&target);
		let link = dir.join("world");
		if !symlink_dir(&target, &link) {
			std::fs::remove_dir_all(&dir).unwrap();
			return;
		}
		let error = LevelStorage::new(&link).delete().unwrap_err().to_string();
		assert!(error.contains("is a link"), "{error}");
		assert!(std::fs::symlink_metadata(&link).is_ok());
		assert_eq!(read(&target.join("level.dat")), "level");
		std::fs::remove_dir_all(&dir).unwrap();
	}
}
