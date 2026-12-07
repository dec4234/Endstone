//! Make vanilla reference worlds and compare Scaffolding world generation with them (milestone 16.1).
//!
//! This is a tool, not a server: it runs the vanilla server of the target version (26.3) and
//! needs Java 25 or later on the PATH (or `--java <path>`). The stage references also need the
//! Java compiler (`javac` on the PATH, or `--javac <path>`).
//!
//! ```sh
//! # 1. Download the vanilla server jar (the SHA-1 is checked) and extract its worldgen data and
//! #    its classes (the game jar and its libraries, for StageDump.java).
//! cargo run -p scaffolding-testbeds --bin worldgen_reference -- fetch
//! # 2. Run the vanilla server once for each reference seed and load the reference chunks. Then
//! #    run StageDump.java (no server) for the Overworld and Nether stage references and router probes.
//! #    `--accept-eula` writes `eula=true`: you accept the Minecraft EULA (https://aka.ms/MinecraftEULA).
//! cargo run -p scaffolding-testbeds --bin worldgen_reference -- generate --accept-eula
//! # 3. Compare a generator with the reference chunks and the stage references, and compute the
//! #    router probes with the Rust overworld router. The reports go to
//! #    target/worldgen-reference/26.3/reports/.
//! cargo run --release -p scaffolding-testbeds --bin worldgen_reference -- compare --generator flat
//! # 4. Compare the vanilla generators of Scaffolding (the overworld, the Nether, and the End with
//! #    their features and structures), with the overworld spawn and a check of each difference
//! #    of the finished overworld and Nether chunks. `--dimension the_end` (or `overworld`,
//! #    `the_nether`) checks one dimension.
//! cargo run --release -p scaffolding-testbeds --bin worldgen_reference -- compare --generator vanilla
//! # Only the stage references (StageDump.java, no server and no EULA), for worlds that exist.
//! # This also runs StructureDump.java: the vanilla structure starts of a square of chunks
//! # (`--structure-radius`, 96 chunks by default) in the Overworld, Nether, and End.
//! cargo run -p scaffolding-testbeds --bin worldgen_reference -- stages
//! # 5. Compare the data that the Rust code makes (the noises, the density functions, the
//! #    overworld noise routers, the spawn targets, the material rules, the heightmap and feature
//! #    block tags, the feature lists of the overworld and End biomes, the structure sets,
//! #    structures, and start pools, and the template pools, processor lists, and pool aliases)
//! #    with the extracted data pack.
//! cargo run -p scaffolding-testbeds --bin worldgen_reference -- check-data
//! # 6. Measure the overworld and Nether generators in release mode (no reference data needed): the
//! #    time of each stage, the spawn search, and the finished chunks with different worker counts
//! #    and request orders. `--dimension overworld` or `--dimension the_nether` measures one of them.
//! cargo run --release -p scaffolding-testbeds --bin worldgen_reference -- bench --seed Scaffolding
//! ```
//!
//! `--seed <text>` (more than once) selects other seeds than the reference seeds.
//! `generate --force` makes the worlds and the stage references again. `generate` also makes them
//! again when `REFERENCE_AREAS` changes.

use anyhow::{Context, bail};
use scaffolding::Chunk;
use scaffolding::instance::dimension::DimensionKey;
use scaffolding::instance::generator::{ChunkGenerator, VoidGenerator};
use scaffolding::vanilla::storage::LevelStorage;
use scaffolding::vanilla::storage::level_dat::{LevelData, read_world_seed};
use scaffolding::vanilla::worldgen::end::EndGenerator;
use scaffolding::vanilla::worldgen::feature::TerrainSource;
use scaffolding::vanilla::worldgen::nether::NetherGenerator;
use scaffolding::vanilla::worldgen::overworld::OverworldGenerator;
use scaffolding::vanilla::worldgen::reference::{
	BlockTags, DimensionReport, FOSSIL_STAGE_FILE, HeightmapRules, NETHER_LOOKUPS_FILE, PROBES_FILE, ProbeCheck, REFERENCE_AREAS, REFERENCE_SEEDS, ReferenceChunk, ReferenceRead, STAGE_DUMP_JAVA,
	STAGES_FILE, STRUCTURE_DUMP_JAVA, STRUCTURES_FILE, SeedReport, SpawnCheck, Stage, StageReference, StructureDumpDimension, check_biome_feature_data, check_density_function_data,
	check_heightmap_tag_data, check_material_data, check_nether_data, check_noise_data, check_noise_settings_data, check_pool_data, check_spawn_target_data, check_structure_data,
	compare_nether_probes, compare_probes, dimension_type, parse_probes, parse_structure_dump, read_reference_entities, try_line,
};
use scaffolding::vanilla::worldgen::seed::parse_seed;
use scaffolding::vanilla::worldgen::structure::beardifier::Beardifier;
use scaffolding::vanilla::worldgen::structure::template::StructureTemplates;
use scaffolding::vanilla::worldgen::structure::{BoundingBox, StructureSource, StructureState, TerrainAdaptation, structure};
use scaffolding::vanilla::worldgen::{SERVER_JAR_SHA1, SERVER_JAR_URL, TARGET_VERSION, WORLDGEN_DATA_FOLDERS};
use scaffolding::vanilla::{flat_vanilla_generator, vanilla_generator};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

struct Options {
	command: String,
	seeds: Vec<String>,
	generator: String,
	java: String,
	javac: String,
	accept_eula: bool,
	force: bool,
	/// The dimensions that `compare` checks (`--dimension`), or all if empty.
	dimensions: Vec<String>,
	/// The radius in chunks of the area of `StructureDump.java` (`--structure-radius`).
	structure_radius: i32,
}

fn main() -> anyhow::Result<()> {
	let options = parse_options()?;
	let work = work_dir();
	std::fs::create_dir_all(&work)?;
	match options.command.as_str() {
		"fetch" => fetch(&work),
		"generate" => generate(&work, &options),
		"compare" => compare(&work, &options),
		"stages" => stages(&work, &options),
		"check-data" => check_data(&work),
		"bench" => bench(&options),
		"all" => {
			fetch(&work)?;
			generate(&work, &options)?;
			check_data(&work)?;
			compare(&work, &options)
		}
		other => bail!("unknown command `{other}`: use fetch, generate, stages, compare, check-data, bench, or all"),
	}
}

fn parse_options() -> anyhow::Result<Options> {
	let mut args = std::env::args().skip(1);
	let mut options = Options {
		command: args.next().unwrap_or_else(|| "all".into()),
		seeds: Vec::new(),
		generator: "flat".into(),
		java: "java".into(),
		javac: "javac".into(),
		accept_eula: false,
		force: false,
		dimensions: Vec::new(),
		structure_radius: 96,
	};
	while let Some(arg) = args.next() {
		match arg.as_str() {
			"--seed" => options.seeds.push(args.next().context("--seed needs a value")?),
			"--generator" => options.generator = args.next().context("--generator needs a value")?,
			"--java" => options.java = args.next().context("--java needs a value")?,
			"--javac" => options.javac = args.next().context("--javac needs a value")?,
			"--accept-eula" => options.accept_eula = true,
			"--force" => options.force = true,
			"--dimension" => options.dimensions.push(args.next().context("--dimension needs a value (overworld, the_nether, or the_end)")?),
			"--structure-radius" => options.structure_radius = args.next().context("--structure-radius needs a value")?.parse().context("--structure-radius needs a number")?,
			other => bail!("unknown option `{other}`"),
		}
	}
	if options.seeds.is_empty() {
		options.seeds = REFERENCE_SEEDS.iter().map(|s| s.to_string()).collect();
	}
	Ok(options)
}

/// `target/worldgen-reference/<version>` in the workspace.
fn work_dir() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("..")
		.join("..")
		.join("target")
		.join("worldgen-reference")
		.join(TARGET_VERSION)
}

/// The folder of one seed's world. A seed text that is not a number uses its parsed seed.
fn seed_dir(work: &Path, seed_text: &str) -> anyhow::Result<PathBuf> {
	let seed = parse_seed(seed_text).context("an empty seed gives a random world, so it cannot be a reference")?;
	Ok(work.join("seeds").join(format!("seed_{seed}")))
}

fn fetch(work: &Path) -> anyhow::Result<()> {
	let jar = work.join("server.jar");
	if !jar.exists() || sha1_hex(&std::fs::read(&jar)?) != SERVER_JAR_SHA1 {
		println!("Downloading the {TARGET_VERSION} server jar");
		let status = Command::new("curl")
			.args(["--fail", "--location", "--silent", "--show-error", "--output"])
			.arg(&jar)
			.arg(SERVER_JAR_URL)
			.status()?;
		if !status.success() {
			bail!("curl failed: {status}");
		}
		let hash = sha1_hex(&std::fs::read(&jar)?);
		if hash != SERVER_JAR_SHA1 {
			std::fs::remove_file(&jar)?;
			bail!("the server jar has SHA-1 {hash}, not {SERVER_JAR_SHA1}");
		}
	}
	println!("Server jar: {} (SHA-1 matches)", jar.display());

	// The server jar is a bundler: the game is in META-INF/versions/<version>/server-<version>.jar.
	let mut outer = zip::ZipArchive::new(std::fs::File::open(&jar)?)?;
	let mut list = String::new();
	outer.by_name("META-INF/versions.list")?.read_to_string(&mut list)?;
	let inner_path = list.lines().find_map(|l| l.split('\t').nth(2)).context("META-INF/versions.list is empty")?;
	let mut inner_bytes = Vec::new();
	outer.by_name(&format!("META-INF/versions/{inner_path}"))?.read_to_end(&mut inner_bytes)?;
	let mut inner = zip::ZipArchive::new(std::io::Cursor::new(inner_bytes))?;

	let data = work.join("datapack");
	let _ = std::fs::remove_dir_all(&data);
	let mut count = 0;
	for i in 0..inner.len() {
		let mut entry = inner.by_index(i)?;
		let name = entry.name().to_string();
		if entry.is_dir() || !WORLDGEN_DATA_FOLDERS.iter().any(|f| name.starts_with(f)) {
			continue;
		}
		let out = data.join(&name);
		std::fs::create_dir_all(out.parent().expect("a file has a folder"))?;
		let mut bytes = Vec::new();
		entry.read_to_end(&mut bytes)?;
		std::fs::write(out, bytes)?;
		count += 1;
	}
	println!("Extracted {count} data files to {}", data.display());

	// The classes for StageDump.java: the game jar and the libraries of the bundler.
	let classes = work.join("classpath");
	let _ = std::fs::remove_dir_all(&classes);
	std::fs::create_dir_all(&classes)?;
	std::fs::write(classes.join(inner_path.rsplit('/').next().unwrap_or("server.jar")), inner.into_inner().into_inner())?;
	let mut libraries = String::new();
	outer.by_name("META-INF/libraries.list")?.read_to_string(&mut libraries)?;
	let mut jars = 1;
	for path in libraries.lines().filter_map(|l| l.split('\t').nth(2)) {
		let mut bytes = Vec::new();
		outer.by_name(&format!("META-INF/libraries/{path}"))?.read_to_end(&mut bytes)?;
		let out = classes.join("libraries").join(path);
		std::fs::create_dir_all(out.parent().expect("a file has a folder"))?;
		std::fs::write(out, bytes)?;
		jars += 1;
	}
	println!("Extracted {jars} jars (the game and its libraries) to {}", classes.display());
	Ok(())
}

fn sha1_hex(bytes: &[u8]) -> String {
	use sha1::Digest;
	sha1::Sha1::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// The vanilla server, with its console output as lines.
struct Server {
	child: Child,
	stdin: ChildStdin,
	lines: Receiver<String>,
}

impl Server {
	fn start(java: &str, jar: &Path, dir: &Path) -> anyhow::Result<Self> {
		let log = std::fs::File::create(dir.join("server-output.log"))?;
		let mut child = Command::new(java)
			.args(["-Xms1G", "-Xmx3G", "-jar"])
			.arg(jar)
			.arg("--nogui")
			.current_dir(dir)
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.stderr(Stdio::inherit())
			.spawn()
			.with_context(|| format!("start `{java}`"))?;
		let stdin = child.stdin.take().expect("piped");
		let stdout = child.stdout.take().expect("piped");
		let (send, lines) = channel();
		std::thread::spawn(move || {
			let mut log = log;
			for line in BufReader::new(stdout).lines().map_while(Result::ok) {
				let _ = writeln!(log, "{line}");
				if send.send(line).is_err() {
					break;
				}
			}
		});
		Ok(Self {
			child,
			stdin,
			lines,
		})
	}

	fn command(&mut self, command: &str) -> anyhow::Result<()> {
		writeln!(self.stdin, "{command}")?;
		self.stdin.flush()?;
		Ok(())
	}

	/// Wait for a line that has `text`.
	fn wait_for(&mut self, text: &str, timeout: Duration) -> anyhow::Result<()> {
		let end = Instant::now() + timeout;
		loop {
			match self.lines.recv_timeout(end.saturating_duration_since(Instant::now())) {
				Ok(line) if line.contains(text) => return Ok(()),
				Ok(_) => {}
				Err(RecvTimeoutError::Timeout) => bail!("no `{text}` from the server in {timeout:?}"),
				Err(RecvTimeoutError::Disconnected) => bail!("the server stopped before `{text}`"),
			}
		}
	}

	fn stop(mut self) -> anyhow::Result<()> {
		self.command("stop")?;
		let end = Instant::now() + Duration::from_secs(120);
		while Instant::now() < end {
			if let Some(status) = self.child.try_wait()? {
				println!("  server stopped ({status})");
				return Ok(());
			}
			std::thread::sleep(Duration::from_millis(250));
		}
		self.child.kill()?;
		bail!("the server did not stop in 120 seconds");
	}
}

fn free_port() -> anyhow::Result<u16> {
	Ok(std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// The text of the `complete` files: the version and a hash of the reference areas, so that a
/// change of the areas makes the worlds and the stage references again.
fn complete_marker() -> String {
	format!(
		"{TARGET_VERSION}
areas {}
",
		sha1_hex(format!("{REFERENCE_AREAS:?}").as_bytes())
	)
}

fn is_complete(path: &Path) -> bool {
	std::fs::read_to_string(path).is_ok_and(|text| text == complete_marker())
}

/// The text of the `complete` file of the stage references: `complete_marker` and a hash of
/// StageDump.java, so that a change of the tool makes the stage references again.
fn stages_marker() -> String {
	format!(
		"{}stagedump {} fossil {FOSSIL_SEED} {FOSSIL_CHUNK:?} {FOSSIL_BOX:?}\n",
		complete_marker(),
		sha1_hex(STAGE_DUMP_JAVA.as_bytes())
	)
}

fn stages_complete(path: &Path) -> bool {
	std::fs::read_to_string(path).is_ok_and(|text| text == stages_marker())
}

fn generate(work: &Path, options: &Options) -> anyhow::Result<()> {
	for seed_text in &options.seeds {
		let dir = seed_dir(work, seed_text)?;
		let complete = dir.join("complete");
		if is_complete(&complete) && !options.force {
			println!("Seed `{seed_text}`: the world is ready ({})", dir.display());
		} else {
			if complete.exists() && !options.force {
				println!("Seed `{seed_text}`: the reference areas changed, so the reference chunks will be refreshed");
			}
			let accepted = std::fs::read_to_string(dir.join("eula.txt")).is_ok_and(|text| text.lines().any(|line| line.trim() == "eula=true"));
			if !accepted && !options.accept_eula {
				bail!("the vanilla server runs only if you accept the Minecraft EULA (https://aka.ms/MinecraftEULA): add --accept-eula");
			}
			let jar = std::fs::canonicalize(work.join("server.jar")).context("no server jar: run `fetch` first")?;
			make_world(&jar, &dir, seed_text, options)?;
		}
		for key in [DimensionKey::OVERWORLD, DimensionKey::THE_NETHER] {
			make_stages(work, &dir, seed_text, key, options)?;
		}
		make_structures(work, &dir, seed_text, options)?;
	}
	Ok(())
}

/// Only the stage references (no server, so no EULA): StageDump.java for each seed.
fn stages(work: &Path, options: &Options) -> anyhow::Result<()> {
	for seed_text in &options.seeds {
		let dir = seed_dir(work, seed_text)?;
		for key in [DimensionKey::OVERWORLD, DimensionKey::THE_NETHER] {
			make_stages(work, &dir, seed_text, key, options)?;
		}
		make_structures(work, &dir, seed_text, options)?;
	}
	Ok(())
}

fn make_world(jar: &Path, dir: &Path, seed_text: &str, options: &Options) -> anyhow::Result<()> {
	let complete = dir.join("complete");
	println!("Seed `{seed_text}`: making the reference world in {}", dir.display());
	std::fs::create_dir_all(dir)?;
	if complete.exists() {
		std::fs::remove_file(&complete)?;
	}
	if options.force && dir.join("world").exists() {
		// The world path is fixed within the generated seed directory.
		let world = dir.join("world").canonicalize()?;
		anyhow::ensure!(world.parent() == Some(dir.canonicalize()?.as_path()), "world directory is outside the reference seed directory");
		std::fs::remove_dir_all(world)?;
	}
	if options.accept_eula {
		std::fs::write(dir.join("eula.txt"), "eula=true\n")?;
	}
	let properties = [
		format!("level-seed={seed_text}"),
		"level-name=world".into(),
		"level-type=minecraft\\:normal".into(),
		"generate-structures=true".into(),
		"online-mode=false".into(),
		"server-ip=127.0.0.1".into(),
		format!("server-port={}", free_port()?),
		"enable-query=false".into(),
		"enable-rcon=false".into(),
		"spawn-protection=0".into(),
		"view-distance=4".into(),
		"simulation-distance=4".into(),
		"sync-chunk-writes=true".into(),
	];
	std::fs::write(dir.join("server.properties"), properties.join("\n") + "\n")?;

	let mut server = Server::start(&options.java, jar, dir)?;
	server.wait_for("Done (", Duration::from_secs(600))?;
	for area in REFERENCE_AREAS {
		let (x1, z1, x2, z2) = area.block_bounds();
		server.command(&format!("execute in {} run forceload add {x1} {z1} {x2} {z2}", area.dimension))?;
	}

	let storage = LevelStorage::new(dir.join("world"));
	let end = Instant::now() + Duration::from_secs(900);
	loop {
		server.command("save-all flush")?;
		server.wait_for("Saved the game", Duration::from_secs(300))?;
		let waiting = unfinished_chunks(&storage, &dir.join("check"))?;
		if waiting == 0 {
			break;
		}
		if Instant::now() > end {
			let _ = server.stop();
			bail!("{waiting} reference chunks are not finished after 15 minutes");
		}
		println!("  {waiting} reference chunks are not finished yet");
		std::thread::sleep(Duration::from_secs(3));
	}
	for key in [DimensionKey::OVERWORLD, DimensionKey::THE_NETHER, DimensionKey::THE_END] {
		server.command(&format!("execute in {key} run forceload remove all"))?;
	}
	server.stop()?;
	let _ = std::fs::remove_dir_all(dir.join("check"));
	std::fs::write(&complete, complete_marker())?;
	println!("  all reference chunks are finished");
	Ok(())
}

/// The chunks of the reference areas for one dimension, each one time.
fn stage_chunks(key: &str) -> Vec<scaffolding::ChunkPos> {
	let mut seen = HashSet::new();
	REFERENCE_AREAS.iter().filter(|a| a.dimension == key).flat_map(|a| a.chunks()).filter(|pos| seen.insert(*pos)).collect()
}

/// The jars of the vanilla classes (the game jar and its libraries), sorted.
fn vanilla_jars(work: &Path) -> anyhow::Result<Vec<PathBuf>> {
	let classes = work.join("classpath");
	if !classes.exists() {
		bail!("no vanilla classes in {}: run `fetch` again", classes.display());
	}
	let mut jars = Vec::new();
	let mut stack = vec![classes];
	while let Some(folder) = stack.pop() {
		for entry in std::fs::read_dir(&folder)? {
			let path = entry?.path();
			if path.is_dir() {
				stack.push(path);
			} else if path.extension().is_some_and(|e| e == "jar") {
				jars.push(path);
			}
		}
	}
	jars.sort();
	Ok(jars)
}

/// Compile a Java tool of the testbed (`source_text` as `<name>.java`) into `tool` when it is new
/// or changed. `classpath` has the vanilla jars and the other classes it needs.
fn compile_tool(options: &Options, tool: &Path, name: &str, source_text: &str, classpath: &[PathBuf]) -> anyhow::Result<()> {
	std::fs::create_dir_all(tool)?;
	let source = tool.join(format!("{name}.java"));
	let class = tool.join(format!("{name}.class"));
	if class.exists() && std::fs::read_to_string(&source).ok().as_deref() == Some(source_text) {
		return Ok(());
	}
	std::fs::write(&source, source_text)?;
	let status = Command::new(&options.javac)
		.args(["-encoding", "UTF-8", "-nowarn", "-cp"])
		.arg(std::env::join_paths(classpath)?)
		.arg("-d")
		.arg(tool)
		.arg(&source)
		.status()
		.with_context(|| format!("start `{}`", options.javac))?;
	if !status.success() {
		let _ = std::fs::remove_file(&class);
		bail!("javac failed for {name}.java: {status}");
	}
	Ok(())
}

/// The text of the `complete` file of the structure dump: the marker, a hash of
/// StructureDump.java, and the radius.
fn structures_marker(radius: i32) -> String {
	format!(
		"{}structuredump {} radius {radius}\n",
		complete_marker(),
		sha1_hex([STRUCTURE_DUMP_JAVA, STAGE_DUMP_JAVA].concat().as_bytes())
	)
}

/// Run StructureDump.java (no server runs): the vanilla structure tries of the chunks within
/// `--structure-radius` of 0, 0 in the Overworld, Nether, and End, in `<seed dir>/structures/`.
fn make_structures(work: &Path, dir: &Path, seed_text: &str, options: &Options) -> anyhow::Result<()> {
	let out = dir.join("structures");
	let complete = out.join("complete");
	let marker = structures_marker(options.structure_radius);
	if std::fs::read_to_string(&complete).is_ok_and(|t| t == marker) && !options.force {
		println!("Seed `{seed_text}`: the structure dump is ready ({})", out.display());
		return Ok(());
	}
	let seed = parse_seed(seed_text).context("a reference seed is not empty")?;
	let jars = vanilla_jars(work)?;
	let stage_tool = work.join("stagedump");
	compile_tool(options, &stage_tool, "StageDump", STAGE_DUMP_JAVA, &jars)?;
	let tool = work.join("structuredump");
	let mut classpath = jars;
	classpath.push(stage_tool.clone());
	compile_tool(options, &tool, "StructureDump", STRUCTURE_DUMP_JAVA, &classpath)?;
	classpath.push(tool);

	let _ = std::fs::remove_dir_all(&out);
	std::fs::create_dir_all(&out)?;
	let radius = options.structure_radius.to_string();
	println!("Seed `{seed_text}`: StructureDump in a radius of {radius} chunks");
	let status = Command::new(&options.java)
		.current_dir(&out)
		.args(["-Xms1G", "-Xmx3G", "-cp"])
		.arg(std::env::join_paths(&classpath)?)
		.arg("StructureDump")
		.arg(seed.to_string())
		.arg(&radius)
		.arg(&radius)
		.arg(&radius)
		.arg(out.join(STRUCTURES_FILE))
		.stdout(Stdio::null())
		.status()
		.with_context(|| format!("start `{}`", options.java))?;
	if !status.success() || !out.join(STRUCTURES_FILE).exists() {
		bail!("StructureDump failed for seed `{seed_text}`: {status}");
	}
	std::fs::write(&complete, marker)?;
	println!("  structure dump: {}", out.display());
	Ok(())
}

// The single piece of the seed 12345 fossil start at (-22, 6), from StructureDump.
const FOSSIL_SEED: i64 = 12345;
const FOSSIL_CHUNK: scaffolding::ChunkPos = scaffolding::ChunkPos::new(-22, 6);
const FOSSIL_BOX: [i32; 6] = [-352, 33, 100, -352, 36, 102];

fn stage_dir(dir: &Path, key: &str) -> PathBuf {
	dir.join("stages").join(key.trim_start_matches("minecraft:"))
}

/// Run StageDump.java with the pinned vanilla server classes, without starting the server.
fn make_stages(work: &Path, dir: &Path, seed_text: &str, key: &str, options: &Options) -> anyhow::Result<()> {
	let out = stage_dir(dir, key);
	let complete = out.join("complete");
	if stages_complete(&complete) && !options.force {
		println!("Seed `{seed_text}`: the stage references are ready ({})", out.display());
		return Ok(());
	}
	let seed = parse_seed(seed_text).context("a reference seed is not empty")?;
	let fossil = key == DimensionKey::THE_NETHER && seed == FOSSIL_SEED;
	let mut classpath = vanilla_jars(work)?;
	let tool = work.join("stagedump");
	compile_tool(options, &tool, "StageDump", STAGE_DUMP_JAVA, &classpath)?;
	classpath.push(tool);

	if complete.exists() {
		std::fs::remove_file(&complete)?;
	}
	std::fs::create_dir_all(&out)?;
	let chunks = stage_chunks(key);
	let list = out.join("chunks.txt");
	std::fs::write(&list, chunks.iter().map(|p| format!("{} {}\n", p.x, p.z)).collect::<String>())?;
	println!("Seed `{seed_text}`: StageDump for {} {key} chunks", chunks.len());
	// The vanilla logger writes `logs/` in the current folder.
	let mut java = Command::new(&options.java);
	java.current_dir(&out)
		.args(["-Xms1G", "-Xmx3G", "-cp"])
		.arg(std::env::join_paths(&classpath)?)
		.arg("StageDump")
		.arg(seed.to_string())
		.arg(key.trim_start_matches("minecraft:"))
		.arg(&list)
		.arg(&out)
		.stdout(Stdio::null());
	if fossil {
		java.args([FOSSIL_CHUNK.x, FOSSIL_CHUNK.z].into_iter().chain(FOSSIL_BOX).map(|coord| coord.to_string()));
	}
	let status = java.status().with_context(|| format!("start `{}`", options.java))?;
	if !status.success()
		|| !out.join(STAGES_FILE).exists()
		|| !out.join(PROBES_FILE).exists()
		|| (key == DimensionKey::THE_NETHER && !out.join(NETHER_LOOKUPS_FILE).exists())
		|| (fossil && !out.join(FOSSIL_STAGE_FILE).exists())
	{
		bail!("StageDump failed for seed `{seed_text}`, {key}: {status}");
	}
	std::fs::write(&complete, stages_marker())?;
	println!("  stage references: {}", out.display());
	Ok(())
}

/// The number of reference chunks that are not finished. The server has the region files open,
/// so this reads copies of them in `scratch`.
fn unfinished_chunks(storage: &LevelStorage, scratch: &Path) -> anyhow::Result<usize> {
	let mut waiting = 0;
	for area in REFERENCE_AREAS {
		let dimension = dimension_type(area.dimension).expect("a vanilla dimension");
		let region_dir = storage.region_dir(&DimensionKey::new(area.dimension));
		let copy_dir = scratch.join(area.dimension.replace(':', "_"));
		std::fs::create_dir_all(&copy_dir)?;
		for pos in area.chunks() {
			let name = sandstone::protocol::game::world::anvil::region_file_name(pos.x, pos.z);
			let source = region_dir.join(&name);
			if !source.exists() {
				waiting += 1;
				continue;
			}
			std::fs::copy(&source, copy_dir.join(&name))?;
			match ReferenceChunk::read(&copy_dir, pos, &dimension) {
				Ok(ReferenceRead::Finished(_)) => {}
				// A partly written chunk does not parse. Try again later.
				Ok(_) | Err(_) => waiting += 1,
			}
		}
	}
	Ok(waiting)
}

/// The candidate chunk of one generation stage. The vanilla overworld generator makes each stage
/// apart. For the other generators, each stage is the finished chunk of the generator.
fn candidate_stage(generator: &Candidate, pos: scaffolding::ChunkPos, stage: Stage, chunk: &mut Chunk) {
	match generator {
		Candidate::Overworld(overworld) => overworld.generate_stage(pos, stage, chunk),
		Candidate::Nether(nether) => {
			nether.generate_stage(pos, stage, chunk);
		}
		Candidate::End(end) => end.generate(pos, chunk),
		Candidate::Other(generator) => generator.generate(pos, chunk),
	}
}

/// A generator that `compare` checks.
enum Candidate {
	Overworld(Box<OverworldGenerator>),
	Nether(Box<NetherGenerator>),
	End(Box<EndGenerator>),
	Other(Box<dyn ChunkGenerator>),
}

impl Candidate {
	fn generate(&self, pos: scaffolding::ChunkPos, chunk: &mut Chunk) {
		match self {
			Candidate::Overworld(overworld) => overworld.generate(pos, chunk),
			Candidate::Nether(nether) => nether.generate(pos, chunk),
			Candidate::End(end) => end.generate(pos, chunk),
			Candidate::Other(generator) => generator.generate(pos, chunk),
		}
	}

	/// The structure state and the structure source of a vanilla generator.
	fn structures(&self) -> Option<(&StructureState, &dyn StructureSource)> {
		match self {
			Candidate::Overworld(overworld) => Some((overworld.structures(), &**overworld as &dyn StructureSource)),
			Candidate::Nether(nether) => Some((nether.structures(), &**nether as &dyn StructureSource)),
			Candidate::End(end) => Some((end.structures(), &**end as &dyn StructureSource)),
			Candidate::Other(_) => None,
		}
	}
}

fn candidate(name: &str, dimension: &scaffolding::instance::dimension::DimensionType, seed: i64, templates: Option<Arc<StructureTemplates>>) -> anyhow::Result<Candidate> {
	use scaffolding::instance::dimension::DimensionType;
	match name {
		"flat" => Ok(Candidate::Other(Box::new(flat_vanilla_generator(dimension)))),
		"void" => Ok(Candidate::Other(Box::new(VoidGenerator))),
		// `vanilla_generator` gives these generators as a `dyn ChunkGenerator`. `compare` needs the
		// types themselves for the stages, the spawn, and the structures.
		"vanilla" if dimension.name == DimensionType::OVERWORLD.name => {
			let mut overworld = OverworldGenerator::new(seed, *dimension);
			overworld.set_structure_templates(templates);
			Ok(Candidate::Overworld(Box::new(overworld)))
		}
		"vanilla" if dimension.name == DimensionType::THE_NETHER.name => {
			let mut nether = NetherGenerator::new(seed, *dimension);
			nether.set_structure_templates(templates);
			Ok(Candidate::Nether(Box::new(nether)))
		}
		"vanilla" if dimension.name == DimensionType::THE_END.name => {
			let mut end = EndGenerator::new(seed, *dimension);
			end.set_structure_templates(templates);
			Ok(Candidate::End(Box::new(end)))
		}
		"vanilla" => Ok(Candidate::Other(vanilla_generator(dimension, seed))),
		other => bail!("unknown generator `{other}`: use flat, void, or vanilla"),
	}
}

fn compare(work: &Path, options: &Options) -> anyhow::Result<()> {
	let tags = BlockTags::load(&work.join("datapack")).context("no extracted data: run `fetch` first")?;
	if tags.resolve("minecraft:blocks_motion_in_heightmap").is_empty() {
		bail!("the extracted data has no heightmap block tags: run `fetch` again");
	}
	let rules = HeightmapRules::new(&tags);
	let reports_dir = work.join("reports");
	std::fs::create_dir_all(&reports_dir)?;
	// The built-in structure templates (`check-data` compares them with the jar).
	let templates = StructureTemplates::vanilla();
	if templates.is_none() {
		println!("No structure templates: the structures with templates do not start");
	}

	let mut nether_failed = false;
	for seed_text in &options.seeds {
		let dir = seed_dir(work, seed_text)?;
		if !dir.join("complete").exists() {
			bail!("no reference world for seed `{seed_text}`: run `generate` first");
		}
		let storage = LevelStorage::new(dir.join("world"));
		let mut report = SeedReport {
			seed_text: seed_text.clone(),
			parsed_seed: parse_seed(seed_text),
			level_seed: read_world_seed(&storage.level_dat())?,
			generator: options.generator.clone(),
			dimensions: Vec::new(),
			probes: BTreeMap::new(),
			spawn: None,
		};
		for key in [DimensionKey::OVERWORLD, DimensionKey::THE_NETHER, DimensionKey::THE_END] {
			if !options.dimensions.is_empty() && !options.dimensions.iter().any(|d| key.trim_start_matches("minecraft:") == d.trim_start_matches("minecraft:")) {
				continue;
			}
			let dimension = dimension_type(key).expect("a vanilla dimension");
			let seed = report.level_seed.or(report.parsed_seed).context("the reference world has no seed")?;
			if key == DimensionKey::THE_NETHER && options.generator == "vanilla" {
				let (dimension_report, probes) = compare_nether_stages(&dir, &storage, &dimension, seed, &rules, templates.clone())?;
				nether_failed |= !probes.differences.is_empty()
					|| dimension_report.stages.iter().any(|row| {
						let minimum = NETHER_MINIMUM_ROWS.iter().find(|(name, _)| *name == row.name).map(|(_, minimum)| *minimum);
						match minimum {
							Some(minimum) => (row.matched as f64) < minimum * row.total as f64,
							None => !row.is_exact() && !NETHER_INFORMATIONAL_ROWS.contains(&row.name.as_str()),
						}
					});
				report.dimensions.push(dimension_report);
				report.probes.insert(key.to_string(), probes);
				continue;
			}
			let generator = candidate(&options.generator, &dimension, seed, templates.clone())?;
			if let Candidate::Overworld(overworld) = &generator {
				report.spawn = Some(spawn_check(overworld, &storage)?);
			}
			let region_dir = storage.region_dir(&DimensionKey::new(key));
			let mut dimension_report = DimensionReport::new(key);
			let stages = if key == DimensionKey::THE_END {
				None
			} else {
				load_stages(&dir, &dimension, seed)?.map(|(stages, probes)| {
					report.probes.insert(key.to_string(), probes);
					stages
				})
			};
			let mut seen = HashSet::new();
			for pos in REFERENCE_AREAS.iter().filter(|a| a.dimension == key).flat_map(|a| a.chunks()).filter(|pos| seen.insert(*pos)) {
				let finished = match ReferenceChunk::read(&region_dir, pos, &dimension)? {
					ReferenceRead::Finished(reference) => {
						let mut chunk = Chunk::new(pos, &dimension);
						generator.generate(pos, &mut chunk);
						let starts: BTreeSet<String> = match generator.structures() {
							Some((state, source)) => state.starts(source, pos).iter().map(|s| s.structure.name.to_string()).collect(),
							None => BTreeSet::new(),
						};
						dimension_report.compare(&reference, &chunk, &starts, &rules);
						dimension_report.compare_block_entities(&reference, &chunk);
						let entities_dir = region_dir.parent().map(|d| d.join("entities")).unwrap_or_default();
						dimension_report.compare_entities(pos, &read_reference_entities(&entities_dir, pos)?, chunk.generated_entities());
						if let Some((state, source)) = generator.structures() {
							let references = state
								.references(source, pos)
								.into_iter()
								.map(|(name, chunks)| (name.to_string(), chunks.into_iter().collect::<BTreeSet<_>>()))
								.collect::<BTreeMap<_, _>>();
							dimension_report.compare_references(&reference, &references, |name| structure(name).is_some_and(|s| s.pieces_box_known()));
						}
						Some((reference, chunk))
					}
					ReferenceRead::Unfinished(status) => {
						dimension_report.skip(pos, format!("status {status}"));
						None
					}
					ReferenceRead::Missing => {
						dimension_report.skip(pos, "not in the region files");
						None
					}
				};
				let Some(stages) = &stages else { continue };
				if let (Some((finished, _)), Some(biomes)) = (&finished, stages.chunk(pos, Stage::Biomes)?) {
					dimension_report.check_stage_reference(finished, &biomes);
				}
				// The vanilla overworld has no later stages than the carvers, so each difference of
				// the finished chunk must be a block that a later vanilla stage changed.
				if let (Candidate::Overworld(_), Some((finished, chunk)), Some(carvers)) = (&generator, &finished, stages.chunk(pos, Stage::Carvers)?) {
					dimension_report.explain_finished(finished, &carvers, chunk);
				}
				for stage in Stage::ALL {
					match stages.chunk(pos, stage)? {
						Some(reference) => {
							let mut chunk = Chunk::new(pos, &dimension);
							candidate_stage(&generator, pos, stage, &mut chunk);
							dimension_report.compare_stage(stage, &reference, &chunk, &rules);
						}
						None => dimension_report.skip(pos, format!("no {} stage reference", stage.name())),
					}
				}
			}
			if let Some(stages) = &stages
				&& key == DimensionKey::THE_NETHER
				&& seed == FOSSIL_SEED
			{
				let fossil = StageReference::load(&stage_dir(&dir, key).join(FOSSIL_STAGE_FILE), &dimension)?;
				let adapted = fossil.chunk(FOSSIL_CHUNK, Stage::Noise)?.context("no adapted fossil noise record")?;
				let plain = stages.chunk(FOSSIL_CHUNK, Stage::Noise)?.context("no unadapted fossil noise record")?;
				let mut chunk = Chunk::new(FOSSIL_CHUNK, &dimension);
				candidate_stage(&generator, FOSSIL_CHUNK, Stage::Noise, &mut chunk);
				// The Nether candidates have no structure influence in their noise stage yet.
				dimension_report.compare_fossil_noise("fixture", &plain, &adapted, &chunk, &chunk)?;
			}
			let structures = generator.structures();
			if structures.is_some() || key == DimensionKey::THE_NETHER {
				compare_structure_dump(&dir, key, structures, &mut dimension_report)?;
			}
			report.dimensions.push(dimension_report);
		}

		let path = reports_dir.join(format!("{}.md", dir.file_name().expect("a folder name").to_string_lossy()));
		std::fs::write(&path, report.to_markdown())?;
		print_summary(&report, &path);
	}
	if nether_failed {
		bail!("Nether stage comparison differs from vanilla");
	}
	Ok(())
}

/// The Nether rows that can differ from vanilla for a correct candidate, so they do not fail the
/// comparison. The reference server ticked the finished chunks, so the mobs moved and some died,
/// and the blocks of the structure pieces can differ for the causes of
/// `nether_finished_cause`. The row `structure pieces: unexplained differences` checks each
/// block difference (`NETHER_MINIMUM_ROWS`).
const NETHER_INFORMATIONAL_ROWS: [&str; 4] = ["structure pieces: block states", "entities: count by type", "entities: block position", "entities: total count by type"];

/// The Nether rows that fail the comparison only below a minimum part of matched checks. The
/// rows `block states`, `terrain shape`, and the heightmaps of the finished chunks differ for the
/// causes of `nether_finished_cause`, and the `unexplained differences` rows explain each
/// difference. The other orders of `request_orders` cannot give all the orders of the reference
/// server, so a small part of the differences of the decoration order stays unexplained. With
/// the three reference seeds, 97.7% to 99.7% of the differences of the finished chunks are
/// explained, and 1 of 72 differences in the structure pieces is not (a red mushroom that
/// vanilla does not have).
const NETHER_MINIMUM_ROWS: [(&str, f64); 8] = [
	("finished: unexplained differences", 0.97),
	("structure pieces: unexplained differences", 0.95),
	("block states", 0.99),
	("terrain shape", 0.99),
	("heightmap WORLD_SURFACE", 0.99),
	("heightmap OCEAN_FLOOR", 0.99),
	("heightmap MOTION_BLOCKING", 0.99),
	("heightmap MOTION_BLOCKING_NO_LEAVES", 0.99),
];

/// Compare the Nether stages, lookups, and structures with vanilla. The stage chunks have no
/// structures, as in `StageDump.java`. The structure checks use the tries of `StructureDump.java`
/// and the references of the finished vanilla chunks.
fn compare_nether_stages(
	dir: &Path,
	storage: &LevelStorage,
	dimension: &scaffolding::instance::dimension::DimensionType,
	seed: i64,
	rules: &HeightmapRules,
	templates: Option<Arc<StructureTemplates>>,
) -> anyhow::Result<(DimensionReport, ProbeCheck)> {
	let (stages, probes) = load_stages(dir, dimension, seed)?.context("Nether stage references are required (run `stages`)")?;
	let mut generator = NetherGenerator::new(seed, *dimension);
	generator.set_structure_templates(templates.clone());
	let no_adaptation = Beardifier::default();
	let mut report = DimensionReport::new(dimension.name);
	for pos in stage_chunks(dimension.name) {
		let biomes = stages.chunk(pos, Stage::Biomes)?.with_context(|| format!("missing Nether biomes at {pos:?}"))?;
		let noise = stages.chunk(pos, Stage::Noise)?.with_context(|| format!("missing Nether noise at {pos:?}"))?;
		let mut chunk = Chunk::new(pos, dimension);
		generator.fill_biomes(pos, &mut chunk);
		report.compare_stage(Stage::Biomes, &biomes, &chunk, rules);
		generator.fill_noise(pos, &mut chunk, &no_adaptation);
		report.compare_stage(Stage::Noise, &noise, &chunk, rules);
		// The surface and the carvers stages, each from a new chunk.
		for stage in [Stage::Surface, Stage::Carvers] {
			let reference = stages.chunk(pos, stage)?.with_context(|| format!("missing Nether {} at {pos:?}", stage.name()))?;
			let mut chunk = Chunk::new(pos, dimension);
			generator.generate_stage(pos, stage, &mut chunk);
			report.compare_stage(stage, &reference, &chunk, rules);
		}
		report.compared += 1;
	}
	let out = stage_dir(dir, dimension.name);
	report.compare_nether_lookups(&std::fs::read_to_string(out.join(NETHER_LOOKUPS_FILE))?, &generator)?;
	if seed == FOSSIL_SEED {
		let fossil = StageReference::load(&out.join(FOSSIL_STAGE_FILE), dimension)?;
		let adapted = fossil.chunk(FOSSIL_CHUNK, Stage::Noise)?.context("no adapted fossil noise record")?;
		let plain = stages.chunk(FOSSIL_CHUNK, Stage::Noise)?.context("no unadapted fossil noise record")?;
		let mut candidate_plain = Chunk::new(FOSSIL_CHUNK, dimension);
		let mut candidate_adapted = Chunk::new(FOSSIL_CHUNK, dimension);
		let [x0, y0, z0, x1, y1, z1] = FOSSIL_BOX;
		let fixture = Beardifier::for_rigid_piece(BoundingBox::new(x0, y0, z0, x1, y1, z1), TerrainAdaptation::BeardThin, 0);
		generator.fill_noise(FOSSIL_CHUNK, &mut candidate_plain, &no_adaptation);
		generator.fill_noise(FOSSIL_CHUNK, &mut candidate_adapted, &fixture);
		report.compare_fossil_noise("fixture", &plain, &adapted, &candidate_plain, &candidate_adapted)?;
		// The same chunk with the beardifier of the candidate's own structure starts.
		let mut from_starts = Chunk::new(FOSSIL_CHUNK, dimension);
		generator.fill_noise(FOSSIL_CHUNK, &mut from_starts, &generator.beardifier(FOSSIL_CHUNK));
		report.compare_fossil_noise("structure starts", &plain, &adapted, &candidate_plain, &from_starts)?;
	}
	// The same chunks from new generators in other request orders. The features of neighbor
	// chunks overlap, and the chunk that is decorated first sets the block first. The reference
	// server generated the chunks on several threads, so its order is not known. A difference is
	// a difference of the decoration order if one of these orders gives the vanilla block.
	let chunks = stage_chunks(dimension.name);
	let other_orders: Vec<HashMap<scaffolding::ChunkPos, Chunk>> = std::thread::scope(|scope| {
		let workers: Vec<_> = request_orders(&chunks)
			.into_iter()
			.map(|order| {
				let templates = templates.clone();
				scope.spawn(move || {
					let mut generator = NetherGenerator::new(seed, *dimension);
					generator.set_structure_templates(templates);
					if let Order::Decorate(decorations) = &order {
						for pos in decorations {
							generator.decorate_chunk(*pos);
						}
					}
					order
						.requests()
						.into_iter()
						.map(|pos| {
							let mut chunk = Chunk::new(pos, dimension);
							generator.generate(pos, &mut chunk);
							(pos, chunk)
						})
						.collect::<HashMap<_, _>>()
				})
			})
			.collect();
		workers.into_iter().map(|w| w.join().unwrap_or_default()).collect()
	});
	// The references of each finished vanilla chunk.
	let region_dir = storage.region_dir(&DimensionKey::new(dimension.name));
	let mut entity_totals = BTreeMap::new();
	for pos in stage_chunks(dimension.name) {
		match ReferenceChunk::read(&region_dir, pos, dimension)? {
			ReferenceRead::Finished(reference) => {
				// The finished candidate chunk has the structures and the features.
				let mut chunk = Chunk::new(pos, dimension);
				generator.generate(pos, &mut chunk);
				let starts: BTreeSet<String> = generator.structure_starts(pos).iter().map(|s| s.structure.name.to_string()).collect();
				report.compare(&reference, &chunk, &starts, rules);
				let others: Vec<&Chunk> = other_orders.iter().filter_map(|chunks| chunks.get(&pos)).collect();
				report.explain_nether_finished(&reference, &chunk, &others);
				let boxes: Vec<BoundingBox> = TerrainSource::structure_starts(&generator, pos)
					.iter()
					.filter_map(|start| start.pieces.as_ref())
					.flat_map(|pieces| pieces.lock().map(|p| p.iter().map(|piece| piece.bounding_box()).collect::<Vec<_>>()).unwrap_or_default())
					.collect();
				report.compare_structure_blocks(&reference, &chunk, &others, &boxes);
				report.compare_block_entities(&reference, &chunk);
				let entities_dir = region_dir.parent().map(|d| d.join("entities")).unwrap_or_default();
				let entities = read_reference_entities(&entities_dir, pos)?;
				report.compare_entities(pos, &entities, chunk.generated_entities());
				DimensionReport::add_entity_totals(&mut entity_totals, &entities, chunk.generated_entities());
				let references = generator
					.structure_references(pos)
					.into_iter()
					.map(|(name, chunks)| (name.to_string(), chunks.into_iter().collect::<BTreeSet<_>>()))
					.collect::<BTreeMap<_, _>>();
				report.compare_references(&reference, &references, |name| structure(name).is_some_and(|s| s.pieces_box_known()));
			}
			ReferenceRead::Unfinished(status) => report.skip(pos, format!("status {status}")),
			ReferenceRead::Missing => report.skip(pos, "not in the region files"),
		}
	}
	report.compare_entity_totals(&entity_totals);
	compare_structure_dump(dir, dimension.name, Some((generator.structures(), &generator as &dyn StructureSource)), &mut report)?;
	Ok((report, probes))
}

/// The chunks in an order from a seed (a Fisher-Yates shuffle with a fixed generator).
fn shuffled(chunks: &[scaffolding::ChunkPos], seed: u64) -> Vec<scaffolding::ChunkPos> {
	let mut order = chunks.to_vec();
	let mut state = seed.wrapping_mul(0x9e3779b97f4a7c15);
	for i in (1..order.len()).rev() {
		state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
		order.swap(i, (state >> 33) as usize % (i + 1));
	}
	order
}

/// The chunks in a sweep across the area: sorted by the distance along a direction from the
/// seed, with a small random change of each distance, so that near chunks are decorated at
/// near times, as on the reference server.
fn swept(chunks: &[scaffolding::ChunkPos], seed: u64) -> Vec<scaffolding::ChunkPos> {
	let angle = seed as f64 * 2.399963;
	let (dx, dz) = (angle.cos(), angle.sin());
	let mut state = seed.wrapping_mul(0xd1b54a32d192ed03);
	let mut keyed: Vec<(f64, scaffolding::ChunkPos)> = chunks
		.iter()
		.map(|p| {
			state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
			let jitter = (state >> 40) as f64 / (1u64 << 24) as f64 * 3.0;
			(p.x as f64 * dx + p.z as f64 * dz + jitter, *p)
		})
		.collect();
	keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
	keyed.into_iter().map(|(_, p)| p).collect()
}

/// An order to generate the chunks of the reference areas.
enum Order {
	/// Request the chunks in this order.
	Requests(Vec<scaffolding::ChunkPos>),
	/// Decorate these chunks in this order, then request the chunks of the areas.
	Decorate(Vec<scaffolding::ChunkPos>),
}

impl Order {
	fn requests(self) -> Vec<scaffolding::ChunkPos> {
		match self {
			Self::Requests(order) => order,
			// The chunks of the areas are the ones with all 8 neighbors in the list.
			Self::Decorate(decorations) => {
				let set: HashSet<_> = decorations.iter().copied().collect();
				decorations
					.iter()
					.copied()
					.filter(|p| (-1..=1).all(|dz| (-1..=1).all(|dx| set.contains(&scaffolding::ChunkPos::new(p.x + dx, p.z + dz)))))
					.collect()
			}
		}
	}
}

/// The number of shuffled request orders and shuffled decoration orders in `request_orders`.
/// More orders explain more differences of the decoration order, and each order generates all
/// the chunks again (on its own thread).
const ORDER_SHUFFLES: u64 = 32;

/// Other orders to generate a list of chunks: the decoration of each area and the two rings of
/// chunks around it (vanilla also decorates them, for the light of the area) in the order of
/// `/forceload add` (X, then Z), in its reverse, and in shuffles, and the requests of the chunks
/// in the reverse order, in the order by X then Z and its reverse, and in shuffles. The shuffles
/// have fixed seeds.
fn request_orders(chunks: &[scaffolding::ChunkPos]) -> Vec<Order> {
	let mut orders = Vec::new();
	let mut border: Vec<scaffolding::ChunkPos> = Vec::new();
	for area in REFERENCE_AREAS.iter().filter(|a| chunks.contains(&scaffolding::ChunkPos::new(a.center_x, a.center_z))) {
		let r = area.radius + 3;
		for dx in -r..=r {
			for dz in -r..=r {
				let pos = scaffolding::ChunkPos::new(area.center_x + dx, area.center_z + dz);
				if !border.contains(&pos) {
					border.push(pos);
				}
			}
		}
	}
	orders.push(Order::Decorate(border.clone()));
	orders.push(Order::Decorate(border.iter().rev().copied().collect()));
	orders.push(Order::Requests(chunks.iter().rev().copied().collect()));
	let mut by_x = chunks.to_vec();
	by_x.sort_by_key(|p| (p.x, p.z));
	orders.push(Order::Requests(by_x.iter().rev().copied().collect()));
	orders.push(Order::Requests(by_x));
	for seed in 1..=ORDER_SHUFFLES {
		orders.push(Order::Requests(shuffled(chunks, seed)));
		orders.push(Order::Decorate(shuffled(&border, seed + 1000)));
		orders.push(Order::Decorate(swept(&border, seed)));
	}
	orders
}

/// Compare the structure tries of a vanilla generator with the structure dump of the seed, if it
/// has one. The tries of the chunks run on several threads.
fn compare_structure_dump(dir: &Path, key: &str, structures: Option<(&StructureState, &dyn StructureSource)>, report: &mut DimensionReport) -> anyhow::Result<()> {
	let file = dir.join("structures").join(STRUCTURES_FILE);
	let Ok(text) = std::fs::read_to_string(&file) else {
		println!("  no structure dump ({}): run `stages` to make it", file.display());
		return Ok(());
	};
	let dump = parse_structure_dump(&text)?;
	let Some(vanilla): Option<&StructureDumpDimension> = dump.get(key.trim_start_matches("minecraft:")) else {
		return Ok(());
	};
	let Some((state, source)) = structures else {
		report.compare_structure_dump(vanilla, &BTreeMap::new(), &HashMap::new());
		return Ok(());
	};
	let started = Instant::now();
	let rings: BTreeMap<String, Vec<scaffolding::ChunkPos>> = state.ring_positions(source).iter().map(|(name, r)| (name.to_string(), r.order.clone())).collect();
	let radius = vanilla.radius;
	let positions: Vec<scaffolding::ChunkPos> = (-radius..=radius).flat_map(|x| (-radius..=radius).map(move |z| scaffolding::ChunkPos::new(x, z))).collect();
	let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
	let per_thread = positions.len().div_ceil(threads).max(1);
	let tries: HashMap<scaffolding::ChunkPos, Vec<String>> = std::thread::scope(|scope| {
		let workers: Vec<_> = positions
			.chunks(per_thread)
			.map(|part| {
				scope.spawn(move || {
					part.iter()
						.filter_map(|pos| {
							let lines: Vec<String> = state.tries(source, *pos).iter().map(try_line).collect();
							(!lines.is_empty()).then_some((*pos, lines))
						})
						.collect::<Vec<_>>()
				})
			})
			.collect();
		workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
	});
	report.compare_structure_dump(vanilla, &rings, &tries);
	println!("  {key}: structure tries of {} chunks ({:.1} s)", positions.len(), started.elapsed().as_secs_f64());
	Ok(())
}

/// The world spawn of the reference world (`level.dat`) and of the overworld generator.
fn spawn_check(overworld: &OverworldGenerator, storage: &LevelStorage) -> anyhow::Result<SpawnCheck> {
	let vanilla = LevelData::read(&storage.level_dat())?.and_then(|data| data.spawn).map(|s| (s.x, s.y, s.z));
	// The block under the vanilla spawn, from the finished vanilla chunk.
	let vanilla_ground = match vanilla {
		Some((x, y, z)) => {
			let dimension = dimension_type(DimensionKey::OVERWORLD).expect("a vanilla dimension");
			let region_dir = storage.region_dir(&DimensionKey::new(DimensionKey::OVERWORLD));
			match ReferenceChunk::read(&region_dir, scaffolding::ChunkPos::of_block(x, z), &dimension)? {
				ReferenceRead::Finished(chunk) => chunk
					.chunk
					.block(x.rem_euclid(16) as u8, y - 1, z.rem_euclid(16) as u8)
					.and_then(scaffolding::instance::block::state_string),
				_ => None,
			}
		}
		None => None,
	};
	let started = Instant::now();
	let check = SpawnCheck {
		vanilla,
		origin: overworld.spawn_origin(),
		candidate: overworld.initial_spawn(),
		vanilla_ground,
	};
	println!("  overworld spawn: {} ({:.2} s)", check.describe(), started.elapsed().as_secs_f64());
	Ok(check)
}

/// Measure the overworld and Nether generators in release mode and compare fresh generators with
/// different worker counts and request orders. `--dimension` selects one of them.
fn bench(options: &Options) -> anyhow::Result<()> {
	use scaffolding::instance::dimension::DimensionType;
	if cfg!(debug_assertions) {
		println!("Note: this is a debug build. Use `--release` for the times.");
	}
	let seed_text = options.seeds.first().context("no seed")?;
	let seed = parse_seed(seed_text).unwrap_or(0);
	let selected = |name: &str| options.dimensions.is_empty() || options.dimensions.iter().any(|d| d.trim_start_matches("minecraft:") == name.trim_start_matches("minecraft:"));
	for dimension in [DimensionType::OVERWORLD, DimensionType::THE_NETHER] {
		if !selected(dimension.name) {
			continue;
		}
		println!("{}:", dimension.name);
		if dimension.name == DimensionType::OVERWORLD.name {
			let started = Instant::now();
			let generator = OverworldGenerator::new(seed, dimension);
			println!("Seed `{seed_text}` ({seed}): new generator {:.1} ms", ms(started.elapsed()));
			let started = Instant::now();
			let origin = generator.spawn_origin();
			let search = started.elapsed();
			let started = Instant::now();
			let spawn = generator.initial_spawn();
			println!(
				"Spawn: {}, {}, {} (origin {}, {}): noise search {:.1} ms, with the chunk search {:.1} ms",
				spawn.0,
				spawn.1,
				spawn.2,
				origin.0,
				origin.1,
				ms(search),
				ms(started.elapsed())
			);
			bench_chunks(
				dimension,
				|| OverworldGenerator::new(seed, dimension),
				|g, pos, stage, chunk| {
					g.generate_stage(pos, stage, chunk);
				},
			)?;
		} else {
			let started = Instant::now();
			let generator = NetherGenerator::new(seed, dimension);
			println!("Seed `{seed_text}` ({seed}): new generator {:.1} ms", ms(started.elapsed()));
			let started = Instant::now();
			let spawn = generator.spawn_point();
			println!("Arrival position: {}, {}, {}: search {:.1} ms", spawn.x, spawn.y, spawn.z, ms(started.elapsed()));
			bench_chunks(
				dimension,
				|| NetherGenerator::new(seed, dimension),
				|g, pos, stage, chunk| {
					g.generate_stage(pos, stage, chunk);
				},
			)?;
		}
	}
	Ok(())
}

/// The time of each stage and of the finished chunks of one generator, and the differences of
/// the finished chunks with other worker counts and request orders.
fn bench_chunks<G: ChunkGenerator>(
	dimension: scaffolding::instance::dimension::DimensionType,
	new: impl Fn() -> G,
	generate_stage: impl Fn(&G, scaffolding::ChunkPos, Stage, &mut Chunk),
) -> anyhow::Result<()> {
	// A square of 8 x 8 chunks away from the spawn chunks, so that no cache holds them.
	let chunks: Vec<scaffolding::ChunkPos> = (0..64).map(|i| scaffolding::ChunkPos::new(100 + i % 8, -40 + i / 8)).collect();
	println!("{} chunks, one thread, the mean time for one chunk:", chunks.len());
	for stage in Stage::ALL {
		let generator = new();
		let started = Instant::now();
		for pos in &chunks {
			let mut chunk = Chunk::new(*pos, &dimension);
			generate_stage(&generator, *pos, stage, &mut chunk);
		}
		println!("  up to the {} stage: {:.2} ms", stage.name(), ms(started.elapsed()) / chunks.len() as f64);
	}
	// The finished chunks: the 8 x 8 chunks need the terrain of 12 x 12 chunks and the features of
	// 10 x 10 chunks.
	let generator = new();
	let started = Instant::now();
	let baseline: std::collections::HashMap<_, _> = chunks
		.iter()
		.map(|&pos| {
			let mut chunk = Chunk::new(pos, &dimension);
			generator.generate(pos, &mut chunk);
			(pos, chunk)
		})
		.collect();
	println!("  finished, with the features: {:.2} ms per chunk", ms(started.elapsed()) / chunks.len() as f64);

	let rules = HeightmapRules::vanilla();
	let reverse: Vec<_> = chunks.iter().rev().copied().collect();
	for (workers, requests, order) in [(1, &chunks, "original"), (1, &reverse, "reverse"), (4, &reverse, "reverse")] {
		let generator = &new();
		let started = Instant::now();
		let candidates = std::thread::scope(|scope| {
			let jobs: Vec<_> = (0..workers)
				.map(|worker| {
					scope.spawn(move || {
						requests
							.iter()
							.skip(worker)
							.step_by(workers)
							.map(|&pos| {
								let mut chunk = Chunk::new(pos, &dimension);
								generator.generate(pos, &mut chunk);
								chunk
							})
							.collect::<Vec<_>>()
					})
				})
				.collect();
			jobs.into_iter()
				.map(|job| job.join().map_err(|_| anyhow::anyhow!("generation worker failed")))
				.collect::<anyhow::Result<Vec<_>>>()
		})?;
		let elapsed = started.elapsed();
		let mut report = DimensionReport::new(dimension.name);
		let mut different = OrderDifference::default();
		for chunk in candidates.iter().flatten() {
			if let Some(reference) = baseline.get(&chunk.pos()) {
				report.compare_stage(Stage::Biomes, reference, chunk, rules);
				report.compare_stage(Stage::Carvers, reference, chunk, rules);
				different.add(reference, chunk);
			}
		}
		println!(
			"  {workers} worker(s), {order} request order: {:.2} ms per finished chunk ({:.1} ms for 9 chunks)",
			ms(elapsed) / requests.len() as f64,
			ms(elapsed) * 9.0 / requests.len() as f64
		);
		println!(
			"    finished chunks against the original order: {} different blocks in {} chunks, {} different block entities, {} different generated entities",
			different.blocks, different.chunks, different.block_entities, different.entities
		);
		for result in report.stages.iter().filter(|r| r.total > 0) {
			let name = result.name.split_once(" stage: ").map_or(result.name.as_str(), |(_, name)| name);
			println!("    {name}: {}/{} match", result.matched, result.total);
		}
	}
	Ok(())
}

/// The differences of the finished chunks of two request orders.
#[derive(Debug, Default)]
struct OrderDifference {
	blocks: usize,
	chunks: usize,
	block_entities: usize,
	entities: usize,
}

impl OrderDifference {
	fn add(&mut self, a: &Chunk, b: &Chunk) {
		let mut blocks = 0;
		for y in a.min_y()..a.max_y() {
			for z in 0..16u8 {
				for x in 0..16u8 {
					if a.block(x, y, z) != b.block(x, y, z) {
						blocks += 1;
					}
				}
			}
		}
		self.blocks += blocks;
		self.chunks += usize::from(blocks > 0);
		let entities = |c: &Chunk| c.block_entities().map(|(at, e)| (at, e.kind(), e.data.clone())).collect::<Vec<_>>();
		let (ea, eb) = (entities(a), entities(b));
		self.block_entities += ea.iter().filter(|e| !eb.contains(e)).count() + eb.iter().filter(|e| !ea.contains(e)).count();
		let generated = |c: &Chunk| {
			let mut list: Vec<String> = c
				.generated_entities()
				.iter()
				.map(|e| format!("{} {:.3} {:.3} {:.3}", e.kind.name(), e.position.x, e.position.y, e.position.z))
				.collect();
			list.sort();
			list
		};
		let (ga, gb) = (generated(a), generated(b));
		self.entities += ga.iter().filter(|e| !gb.contains(e)).count() + gb.iter().filter(|e| !ga.contains(e)).count();
	}
}

fn ms(duration: Duration) -> f64 {
	duration.as_secs_f64() * 1000.0
}

/// The stage references of a seed and the result of its router probes, or `None` (with a note) if
/// StageDump has not run for it.
fn load_stages(dir: &Path, dimension: &scaffolding::instance::dimension::DimensionType, seed: i64) -> anyhow::Result<Option<(StageReference, ProbeCheck)>> {
	let out = stage_dir(dir, dimension.name);
	if !stages_complete(&out.join("complete")) {
		println!("  no stage references for the current areas and StageDump.java in {}: run `stages` or `generate`", out.display());
		return Ok(None);
	}
	let stages = StageReference::load(&out.join(STAGES_FILE), dimension)?;
	let probes_text = std::fs::read_to_string(out.join(PROBES_FILE))?;
	let probes = parse_probes(&probes_text)?;
	let functions: HashSet<&str> = probes.iter().map(|p| p.function).collect();
	let started = Instant::now();
	let check = if dimension.name == DimensionKey::THE_NETHER {
		compare_nether_probes(seed, &probes)
	} else {
		compare_probes(seed, &probes)
	};
	println!(
		"  stage references: {} records; router probes: {} values of {} functions, point path {}/{}, volume path {}/{} ({:.1} s)",
		stages.len(),
		check.total,
		functions.len(),
		check.point_same,
		check.total,
		check.volume_same,
		check.volume_total,
		started.elapsed().as_secs_f64()
	);
	for d in check.differences.iter().take(10) {
		println!("    - {d}");
	}
	if check.differences.len() > 10 {
		println!("    - ... and {} more (see the report)", check.differences.len() - 10);
	}
	Ok(Some((stages, check)))
}

/// Compare the data that the Rust code makes with the extracted vanilla data pack.
fn check_data(work: &Path) -> anyhow::Result<()> {
	let data = work.join("datapack");
	if !data.exists() {
		bail!("no extracted data: run `fetch` first");
	}
	let checks = [
		check_noise_data(&data)?,
		check_density_function_data(&data)?,
		check_noise_settings_data(&data)?,
		check_material_data(&data)?,
		check_nether_data(&data)?,
		check_spawn_target_data(&data)?,
		check_heightmap_tag_data(&data)?,
		check_biome_feature_data(&data)?,
		check_structure_data(&data)?,
		check_pool_data(&data)?,
	];
	let mut failed = false;
	for check in &checks {
		println!("{}: {} the same, {} different", check.name, check.same, check.differences.len());
		for d in &check.differences {
			println!("  - {d}");
		}
		failed |= !check.differences.is_empty();
	}
	if failed {
		bail!("the Rust data is not the same as the data pack");
	}
	Ok(())
}

fn print_summary(report: &SeedReport, path: &Path) {
	let seed = match (report.parsed_seed, report.level_seed) {
		(Some(a), Some(b)) if a == b => format!("{a}, matches the world"),
		(a, b) => format!("parse_seed {a:?}, the world {b:?}: DIFFERENT"),
	};
	println!("\nSeed `{}` ({seed}), generator {}:", report.seed_text, report.generator);
	for d in &report.dimensions {
		let stages: Vec<String> = d.stages.iter().filter(|s| s.total > 0).map(|s| format!("{} {:.1}%", s.name, s.percent())).collect();
		println!("  {} ({} chunks, {} skipped): {}", d.dimension, d.compared, d.skipped.len(), stages.join(", "));
	}
	println!("  report: {}", path.display());
}
