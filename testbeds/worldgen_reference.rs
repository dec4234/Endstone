//! Make vanilla reference worlds and compare Endstone world generation with them (milestone 16.1).
//!
//! This is a tool, not a server: it runs the vanilla server of the target version (26.3) and
//! needs Java 25 or later on the PATH (or `--java <path>`).
//!
//! ```sh
//! # 1. Download the vanilla server jar (the SHA-1 is checked) and extract its worldgen data.
//! cargo run -p endstone-testbeds --bin worldgen_reference -- fetch
//! # 2. Run the vanilla server once for each reference seed and load the reference chunks.
//! #    `--accept-eula` writes `eula=true`: you accept the Minecraft EULA (https://aka.ms/MinecraftEULA).
//! cargo run -p endstone-testbeds --bin worldgen_reference -- generate --accept-eula
//! # 3. Compare a generator with the reference chunks. The reports go to
//! #    target/worldgen-reference/26.3/reports/.
//! cargo run --release -p endstone-testbeds --bin worldgen_reference -- compare --generator flat
//! # 4. Compare the vanilla generators of Endstone (the End terrain, flat for the others).
//! cargo run --release -p endstone-testbeds --bin worldgen_reference -- compare --generator vanilla
//! ```
//!
//! `--seed <text>` (more than once) selects other seeds than the reference seeds.
//! `generate --force` makes the worlds again.

use anyhow::{Context, bail};
use endstone::Chunk;
use endstone::instance::dimension::DimensionKey;
use endstone::instance::generator::{ChunkGenerator, VoidGenerator};
use endstone_vanilla::{flat_vanilla_generator, vanilla_generator};
use endstone_vanilla::storage::LevelStorage;
use endstone_vanilla::storage::level_dat::read_world_seed;
use endstone_vanilla::worldgen::reference::{BlockTags, DimensionReport, HeightmapRules, REFERENCE_AREAS, REFERENCE_SEEDS, ReferenceChunk, ReferenceRead, SeedReport, dimension_type};
use endstone_vanilla::worldgen::seed::parse_seed;
use endstone_vanilla::worldgen::{SERVER_JAR_SHA1, SERVER_JAR_URL, TARGET_VERSION, WORLDGEN_DATA_FOLDERS};
use std::collections::BTreeSet;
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
		"all" => {
			fetch(&work)?;
			generate(&work, &options)?;
			compare(&work, &options)
		}
		other => bail!("unknown command `{other}`: use fetch, generate, compare, or all"),
	}
}

fn parse_options() -> anyhow::Result<Options> {
	let mut args = std::env::args().skip(1);
	let mut options = Options {
		command: args.next().unwrap_or_else(|| "all".into()),
		seeds: Vec::new(),
		generator: "flat".into(),
		java: "java".into(),
		accept_eula: false,
		force: false,
	};
	while let Some(arg) = args.next() {
		match arg.as_str() {
			"--seed" => options.seeds.push(args.next().context("--seed needs a value")?),
			"--generator" => options.generator = args.next().context("--generator needs a value")?,
			"--java" => options.java = args.next().context("--java needs a value")?,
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

fn generate(work: &Path, options: &Options) -> anyhow::Result<()> {
	if !options.accept_eula {
		bail!("the vanilla server runs only if you accept the Minecraft EULA (https://aka.ms/MinecraftEULA): add --accept-eula");
	}
	let jar = std::fs::canonicalize(work.join("server.jar")).context("no server jar: run `fetch` first")?;
	for seed_text in &options.seeds {
		let dir = seed_dir(work, seed_text)?;
		let complete = dir.join("complete");
		if complete.exists() && !options.force {
			println!("Seed `{seed_text}`: the world is ready ({})", dir.display());
			continue;
		}
		println!("Seed `{seed_text}`: making the reference world in {}", dir.display());
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir)?;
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

		let mut server = Server::start(&options.java, &jar, &dir)?;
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
		std::fs::write(&complete, format!("{TARGET_VERSION}\n"))?;
		println!("  all reference chunks are finished");
	}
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

fn candidate(name: &str, dimension: &endstone::instance::dimension::DimensionType, seed: i64) -> anyhow::Result<Box<dyn ChunkGenerator>> {
	match name {
		"flat" => Ok(Box::new(flat_vanilla_generator(dimension))),
		"void" => Ok(Box::new(VoidGenerator)),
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
		};
		for key in [DimensionKey::OVERWORLD, DimensionKey::THE_NETHER, DimensionKey::THE_END] {
			let dimension = dimension_type(key).expect("a vanilla dimension");
			let seed = report.level_seed.or(report.parsed_seed).context("the reference world has no seed")?;
			let generator = candidate(&options.generator, &dimension, seed)?;
			let region_dir = storage.region_dir(&DimensionKey::new(key));
			let mut dimension_report = DimensionReport::new(key);
			for pos in REFERENCE_AREAS.iter().filter(|a| a.dimension == key).flat_map(|a| a.chunks()) {
				match ReferenceChunk::read(&region_dir, pos, &dimension)? {
					ReferenceRead::Finished(reference) => {
						let mut chunk = Chunk::new(pos, &dimension);
						generator.generate(pos, &mut chunk);
						dimension_report.compare(&reference, &chunk, &BTreeSet::new(), &rules);
					}
					ReferenceRead::Unfinished(status) => dimension_report.skip(pos, format!("status {status}")),
					ReferenceRead::Missing => dimension_report.skip(pos, "not in the region files"),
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
