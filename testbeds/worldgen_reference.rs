//! Make vanilla reference worlds and compare Endstone world generation with them (milestone 16.1).
//!
//! This is a tool, not a server: it runs the vanilla server of the target version (26.3) and
//! needs Java 25 or later on the PATH (or `--java <path>`). The stage references also need the
//! Java compiler (`javac` on the PATH, or `--javac <path>`).
//!
//! ```sh
//! # 1. Download the vanilla server jar (the SHA-1 is checked) and extract its worldgen data and
//! #    its classes (the game jar and its libraries, for StageDump.java).
//! cargo run -p endstone-testbeds --bin worldgen_reference -- fetch
//! # 2. Run the vanilla server once for each reference seed and load the reference chunks. Then
//! #    run StageDump.java (no server) for the overworld stage references and the router probes.
//! #    `--accept-eula` writes `eula=true`: you accept the Minecraft EULA (https://aka.ms/MinecraftEULA).
//! cargo run -p endstone-testbeds --bin worldgen_reference -- generate --accept-eula
//! # 3. Compare a generator with the reference chunks and the stage references, and compute the
//! #    router probes with the Rust overworld router. The reports go to
//! #    target/worldgen-reference/26.3/reports/.
//! cargo run --release -p endstone-testbeds --bin worldgen_reference -- compare --generator flat
//! # 4. Compare the vanilla generators of Endstone (the End terrain, the overworld biomes on flat
//! #    layers, and flat for the nether).
//! cargo run --release -p endstone-testbeds --bin worldgen_reference -- compare --generator vanilla
//! # Only the stage references (StageDump.java, no server and no EULA), for worlds that exist.
//! cargo run -p endstone-testbeds --bin worldgen_reference -- stages
//! # 5. Compare the data that the Rust code makes (the noises, the density functions, and the
//! #    overworld noise routers) with the extracted data pack.
//! cargo run -p endstone-testbeds --bin worldgen_reference -- check-data
//! ```
//!
//! `--seed <text>` (more than once) selects other seeds than the reference seeds.
//! `generate --force` makes the worlds and the stage references again. `generate` also makes them
//! again when `REFERENCE_AREAS` changes.

use anyhow::{Context, bail};
use endstone::Chunk;
use endstone::instance::dimension::DimensionKey;
use endstone::instance::generator::{ChunkGenerator, VoidGenerator};
use endstone_vanilla::storage::LevelStorage;
use endstone_vanilla::storage::level_dat::read_world_seed;
use endstone_vanilla::worldgen::overworld::OverworldGenerator;
use endstone_vanilla::worldgen::reference::{
	BlockTags, DimensionReport, HeightmapRules, PROBES_FILE, ProbeCheck, REFERENCE_AREAS, REFERENCE_SEEDS, ReferenceChunk, ReferenceRead, STAGE_DUMP_JAVA, STAGES_FILE, SeedReport, Stage,
	StageReference, check_density_function_data, check_noise_data, check_noise_settings_data, compare_probes, dimension_type, parse_probes,
};
use endstone_vanilla::worldgen::seed::parse_seed;
use endstone_vanilla::worldgen::{SERVER_JAR_SHA1, SERVER_JAR_URL, TARGET_VERSION, WORLDGEN_DATA_FOLDERS};
use endstone_vanilla::{flat_vanilla_generator, vanilla_generator};
use std::collections::{BTreeSet, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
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
		"all" => {
			fetch(&work)?;
			generate(&work, &options)?;
			check_data(&work)?;
			compare(&work, &options)
		}
		other => bail!("unknown command `{other}`: use fetch, generate, stages, compare, check-data, or all"),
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
	};
	while let Some(arg) = args.next() {
		match arg.as_str() {
			"--seed" => options.seeds.push(args.next().context("--seed needs a value")?),
			"--generator" => options.generator = args.next().context("--generator needs a value")?,
			"--java" => options.java = args.next().context("--java needs a value")?,
			"--javac" => options.javac = args.next().context("--javac needs a value")?,
			"--accept-eula" => options.accept_eula = true,
			"--force" => options.force = true,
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
	Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("target").join("worldgen-reference").join(TARGET_VERSION)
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

fn generate(work: &Path, options: &Options) -> anyhow::Result<()> {
	for seed_text in &options.seeds {
		let dir = seed_dir(work, seed_text)?;
		let complete = dir.join("complete");
		if is_complete(&complete) && !options.force {
			println!("Seed `{seed_text}`: the world is ready ({})", dir.display());
		} else {
			if complete.exists() && !options.force {
				println!("Seed `{seed_text}`: the reference areas or the version changed, so the world is made again");
			}
			if !options.accept_eula {
				bail!("the vanilla server runs only if you accept the Minecraft EULA (https://aka.ms/MinecraftEULA): add --accept-eula");
			}
			let jar = std::fs::canonicalize(work.join("server.jar")).context("no server jar: run `fetch` first")?;
			make_world(&jar, &dir, seed_text, options)?;
		}
		make_stages(work, &dir, seed_text, options)?;
	}
	Ok(())
}

/// Only the stage references (no server, so no EULA): StageDump.java for each seed.
fn stages(work: &Path, options: &Options) -> anyhow::Result<()> {
	for seed_text in &options.seeds {
		make_stages(work, &seed_dir(work, seed_text)?, seed_text, options)?;
	}
	Ok(())
}

fn make_world(jar: &Path, dir: &Path, seed_text: &str, options: &Options) -> anyhow::Result<()> {
	let complete = dir.join("complete");
	println!("Seed `{seed_text}`: making the reference world in {}", dir.display());
	let _ = std::fs::remove_dir_all(dir);
	std::fs::create_dir_all(dir)?;
	std::fs::write(dir.join("eula.txt"), "eula=true\n")?;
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
	server.stop()?;
	let _ = std::fs::remove_dir_all(dir.join("check"));
	std::fs::write(&complete, complete_marker())?;
	println!("  all reference chunks are finished");
	Ok(())
}

/// The overworld chunks of the reference areas, each one time.
fn overworld_chunks() -> Vec<endstone::ChunkPos> {
	let mut seen = HashSet::new();
	REFERENCE_AREAS
		.iter()
		.filter(|a| a.dimension == DimensionKey::OVERWORLD)
		.flat_map(|a| a.chunks())
		.filter(|pos| seen.insert(*pos))
		.collect()
}

/// Run StageDump.java with the classes of the vanilla server jar (no server runs). It writes the
/// overworld stage references and the router probes to `<seed dir>/stages/`.
fn make_stages(work: &Path, dir: &Path, seed_text: &str, options: &Options) -> anyhow::Result<()> {
	let out = dir.join("stages");
	let complete = out.join("complete");
	if is_complete(&complete) && !options.force {
		println!("Seed `{seed_text}`: the stage references are ready ({})", out.display());
		return Ok(());
	}
	let seed = parse_seed(seed_text).context("a reference seed is not empty")?;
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

	// Compile StageDump.java when the source is new or changed.
	let tool = work.join("stagedump");
	std::fs::create_dir_all(&tool)?;
	let source = tool.join("StageDump.java");
	let class = tool.join("StageDump.class");
	if !class.exists() || std::fs::read_to_string(&source).ok().as_deref() != Some(STAGE_DUMP_JAVA) {
		std::fs::write(&source, STAGE_DUMP_JAVA)?;
		let classpath = std::env::join_paths(&jars)?;
		let status = Command::new(&options.javac)
			.args(["-encoding", "UTF-8", "-nowarn", "-cp"])
			.arg(&classpath)
			.arg("-d")
			.arg(&tool)
			.arg(&source)
			.status()
			.with_context(|| format!("start `{}`", options.javac))?;
		if !status.success() {
			let _ = std::fs::remove_file(&class);
			bail!("javac failed for StageDump.java: {status}");
		}
	}

	let _ = std::fs::remove_dir_all(&out);
	std::fs::create_dir_all(&out)?;
	let chunks = overworld_chunks();
	let list = out.join("chunks.txt");
	std::fs::write(&list, chunks.iter().map(|p| format!("{} {}\n", p.x, p.z)).collect::<String>())?;
	println!("Seed `{seed_text}`: StageDump for {} overworld chunks", chunks.len());
	let mut classpath = jars;
	classpath.push(tool);
	// The vanilla logger writes `logs/` in the current folder, so run in the output folder.
	let status = Command::new(&options.java)
		.current_dir(&out)
		.args(["-Xms1G", "-Xmx3G", "-cp"])
		.arg(std::env::join_paths(&classpath)?)
		.arg("StageDump")
		.arg(seed.to_string())
		.arg(&list)
		.arg(&out)
		.stdout(Stdio::null())
		.status()
		.with_context(|| format!("start `{}`", options.java))?;
	if !status.success() || !out.join(STAGES_FILE).exists() || !out.join(PROBES_FILE).exists() {
		bail!("StageDump failed for seed `{seed_text}`: {status}");
	}
	std::fs::write(&complete, complete_marker())?;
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

/// The candidate chunk of one generation stage. No Endstone generator has its stages apart yet,
/// so each stage is the finished chunk of the generator.
fn candidate_stage(generator: &dyn ChunkGenerator, pos: endstone::ChunkPos, _stage: Stage, chunk: &mut Chunk) {
	generator.generate(pos, chunk);
}

fn candidate(name: &str, dimension: &endstone::instance::dimension::DimensionType, seed: i64) -> anyhow::Result<Box<dyn ChunkGenerator>> {
	match name {
		"flat" => Ok(Box::new(flat_vanilla_generator(dimension))),
		"void" => Ok(Box::new(VoidGenerator)),
		// `vanilla_generator` does not use the overworld generator yet (milestone O8), so
		// `compare` takes it here.
		"vanilla" if dimension.name == endstone::instance::dimension::DimensionType::OVERWORLD.name => Ok(Box::new(OverworldGenerator::new(seed, *dimension))),
		"vanilla" => Ok(vanilla_generator(dimension, seed)),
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
			probes: None,
		};
		for key in [DimensionKey::OVERWORLD, DimensionKey::THE_NETHER, DimensionKey::THE_END] {
			let dimension = dimension_type(key).expect("a vanilla dimension");
			let seed = report.level_seed.or(report.parsed_seed).context("the reference world has no seed")?;
			let generator = candidate(&options.generator, &dimension, seed)?;
			let region_dir = storage.region_dir(&DimensionKey::new(key));
			let mut dimension_report = DimensionReport::new(key);
			// The stage references are for the overworld only.
			let stages = if key == DimensionKey::OVERWORLD {
				let loaded = load_stages(&dir, &dimension, seed)?;
				loaded.map(|(stages, probes)| {
					report.probes = Some(probes);
					stages
				})
			} else {
				None
			};
			let mut seen = HashSet::new();
			for pos in REFERENCE_AREAS.iter().filter(|a| a.dimension == key).flat_map(|a| a.chunks()).filter(|pos| seen.insert(*pos)) {
				let finished = match ReferenceChunk::read(&region_dir, pos, &dimension)? {
					ReferenceRead::Finished(reference) => {
						let mut chunk = Chunk::new(pos, &dimension);
						generator.generate(pos, &mut chunk);
						dimension_report.compare(&reference, &chunk, &BTreeSet::new(), &rules);
						Some(reference)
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
				if let (Some(finished), Some(biomes)) = (&finished, stages.chunk(pos, Stage::Biomes)?) {
					dimension_report.check_stage_reference(finished, &biomes);
				}
				for stage in Stage::ALL {
					match stages.chunk(pos, stage)? {
						Some(reference) => {
							let mut chunk = Chunk::new(pos, &dimension);
							candidate_stage(generator.as_ref(), pos, stage, &mut chunk);
							dimension_report.compare_stage(stage, &reference, &chunk, &rules);
						}
						None => dimension_report.skip(pos, format!("no {} stage reference", stage.name())),
					}
				}
			}
			report.dimensions.push(dimension_report);
		}

		let path = reports_dir.join(format!("{}.md", dir.file_name().expect("a folder name").to_string_lossy()));
		std::fs::write(&path, report.to_markdown())?;
		print_summary(&report, &path);
	}
	Ok(())
}

/// The stage references of a seed and the result of its router probes, or `None` (with a note) if
/// StageDump has not run for it.
fn load_stages(dir: &Path, dimension: &endstone::instance::dimension::DimensionType, seed: i64) -> anyhow::Result<Option<(StageReference, ProbeCheck)>> {
	let out = dir.join("stages");
	if !is_complete(&out.join("complete")) {
		println!("  no stage references for the current areas in {}: run `stages` or `generate`", out.display());
		return Ok(None);
	}
	let stages = StageReference::load(&out.join(STAGES_FILE), dimension)?;
	let probes_text = std::fs::read_to_string(out.join(PROBES_FILE))?;
	let probes = parse_probes(&probes_text)?;
	let functions: HashSet<&str> = probes.iter().map(|p| p.function).collect();
	let started = Instant::now();
	let check = compare_probes(seed, &probes);
	println!(
		"  stage references: {} records; router probes: {} values of {} functions, point path {} the same, volume path {} the same ({:.1} s)",
		stages.len(),
		check.total,
		functions.len(),
		check.point_same,
		check.volume_same,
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
	let checks = [check_noise_data(&data)?, check_density_function_data(&data)?, check_noise_settings_data(&data)?];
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
		let stages: Vec<String> = d.stages.iter().map(|s| format!("{} {:.1}%", s.name, s.percent())).collect();
		println!("  {} ({} chunks, {} skipped): {}", d.dimension, d.compared, d.skipped.len(), stages.join(", "));
	}
	println!("  report: {}", path.display());
}
