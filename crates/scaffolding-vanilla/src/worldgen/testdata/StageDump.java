// Writes the vanilla 26.3 Overworld or Nether generation stages and the router probe values for one seed.
// The `worldgen_reference` testbed compiles and runs this file with the classes of the vanilla
// server jar (no server runs):
//   javac -cp <classpath> StageDump.java
//   java -cp <classpath>;. StageDump <seed> <overworld|the_nether> <chunk list file> <output folder> [fossil chunkX chunkZ minX minY minZ maxX maxY maxZ]
//
// The chunk list has one chunk on each line: `<chunk x> <chunk z>`.
//
// For each chunk, it makes a ProtoChunk and runs the stages of NoiseBasedChunkGenerator one at a
// time, in the vanilla order: createBiomes, doFill (the noise), buildSurface, and generateCarvers.
// The three last stages are private parts of buildTerrain, so this calls them by reflection on one
// NoiseChunk, as buildTerrain does. There are no structures (the beardifier is empty), no blending,
// and no features. An optional fossil box produces a separate noise-only record
// in fossil.txt, with the vanilla beard_thin adaptation for the fossil piece.
//
// `stages.txt` has three lines for each chunk and stage:
//   chunk <x> <z> <stage>          stage: biomes, noise, surface, or carvers
//   palette <entry> <entry> ...    biome names, or block states as `/setblock` writes them
//   data <index>[*<count>] ...     palette indices, run-length coded
// The biomes stage has the 4 x 4 x 4 cells in the order Y, Z, X (X changes fastest), from the
// bottom of the world. The other stages have the blocks in the same order.
//
// `probes.txt` has a line for each density function and probe point:
//   probe <function> <x> <y> <z> <point> <volume>
// `point` is the uncached value at one block (sampleValue), and `volume` is the value of the
// chunk volume fill (sampleVolume of the NoiseChunk, as doFill uses it). Both are the raw float
// bits as a decimal int. A dash denotes a point outside the noise volume.
import java.io.PrintWriter;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import java.util.function.Supplier;
import net.minecraft.SharedConstants;
import net.minecraft.commands.arguments.blocks.BlockStateParser;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.level.WorldGenRegion;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.tags.TagLoader;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeManager;
import net.minecraft.world.level.biome.Climate;
import net.minecraft.world.level.biome.MultiNoiseBiomeSource;
import net.minecraft.world.level.biome.MultiNoiseBiomeSourceParameterLists;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.PalettedContainerFactory;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.UpgradeData;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.blending.Blender;
import net.minecraft.world.level.levelgen.densityfunction.DensityFunction;
import net.minecraft.world.level.levelgen.densityfunction.DensityVolume;
import net.minecraft.world.level.levelgen.densityfunction.ScopedDensityBuffer;
import net.minecraft.world.level.levelgen.material.rule.MaterialRule;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.level.levelgen.structure.TerrainAdjustment;

public class StageDump {
    /** The probe points: negative coordinates, cell edges (4 x 8 x 4), the build limits, and far points. */
    static final int[][] PROBE_POINTS = {
        {0, 0, 0}, {1, -64, 2}, {15, 319, 15}, {-1, 63, -1}, {4, 8, 4}, {3, 7, 3}, {-16, 64, -17},
        {7, -1, -9}, {-593, 100, 830}, {2885, -40, -3678}, {-16000, 70, -16000}, {123456, 200, -654321},
    };

    static final int[][] NETHER_PROBE_POINTS = {
        {0, 0, 0}, {3, 7, 3}, {4, 8, 4}, {-1, 31, -1}, {0, 32, 0},
        {-17, 31, 16}, {-16, 32, 15}, {3, 127, -1}, {4, 128, 0},
        {-593, 127, 830}, {-593, 128, 830},
    };

    final boolean nether;
    final RegistryAccess.Frozen registries;
    final NoiseBasedChunkGenerator generator;
    final NoiseGeneratorSettings settings;
    final RandomState randomState;
    final PalettedContainerFactory containers;
    final LevelHeightAccessor height;
    final Map<ChunkPos, ChunkAccess> biomeChunks = new HashMap<>();
    final BiomeManager biomeManager;
    final Aquifer.FluidPicker fluidPicker;
    final Method doFill;
    final Method buildSurface;
    final Method generateCarvers;

    StageDump(long seed, boolean nether) throws Exception {
        this.nether = nether;
        height = nether ? LevelHeightAccessor.create(0, 256) : LevelHeightAccessor.create(-64, 384);
        registries = loadWorldRegistries();
        Holder<NoiseGeneratorSettings> settingsHolder = registries.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(nether ? NoiseGeneratorSettings.NETHER : NoiseGeneratorSettings.OVERWORLD);
        settings = settingsHolder.value();
        MultiNoiseBiomeSource biomeSource = MultiNoiseBiomeSource.createFromPreset(
            registries.lookupOrThrow(Registries.MULTI_NOISE_BIOME_SOURCE_PARAMETER_LIST).getOrThrow(nether ? MultiNoiseBiomeSourceParameterLists.NETHER : MultiNoiseBiomeSourceParameterLists.OVERWORLD));
        generator = new NoiseBasedChunkGenerator(biomeSource, settingsHolder);
        randomState = RandomState.create(registries.lookupOrThrow(Registries.NOISE), seed, settings);

        containers = PalettedContainerFactory.create(registries);

        // The WorldGenRegion biome manager: the noise biome of each quart comes from the chunk that
        // holds it, after its biomes stage.
        biomeManager = new BiomeManager((qx, qy, qz) -> biomeChunk(new ChunkPos(qx >> 2, qz >> 2)).getNoiseBiome(qx, qy, qz), BiomeManager.obfuscateSeed(seed));

        Field picker = NoiseBasedChunkGenerator.class.getDeclaredField("globalFluidPicker");
        picker.setAccessible(true);
        fluidPicker = ((Supplier<Aquifer.FluidPicker>) picker.get(generator)).get();
        doFill = NoiseBasedChunkGenerator.class.getDeclaredMethod("doFill", NoiseChunk.class, ChunkAccess.class);
        buildSurface = NoiseBasedChunkGenerator.class.getDeclaredMethod("buildSurface", ChunkAccess.class, NoiseChunk.class, RandomState.class, BiomeManager.class, Set.class, MaterialRule.class);
        generateCarvers = NoiseBasedChunkGenerator.class.getDeclaredMethod("generateCarvers", ChunkAccess.class, Blender.class, NoiseChunk.class, RandomState.class, BiomeManager.class, WorldGenRegion.class, MaterialRule.class);
        doFill.setAccessible(true);
        buildSurface.setAccessible(true);
        generateCarvers.setAccessible(true);
    }

    /**
     * The world registries as the server loads them: the vanilla data pack of the jar, with the
     * tags of the static registries (WorldLoader). The data pack is what a vanilla server uses.
     * Then the tags of the static registries are bound, as the server does after it loads its
     * resources (`ReloadableServerResources.updateStaticRegistryTags`). Without this,
     * `BlockState.is(tag)` is always false, and the carvers carve the `uncarvable` bedrock.
     */
    static RegistryAccess.Frozen loadWorldRegistries() {
        MultiPackResourceManager resources = new MultiPackResourceManager(PackType.SERVER_DATA, List.of(ServerPacksSource.createVanillaPackSource().fullResources()));
        RegistryAccess.Frozen statics = RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY);
        List<Registry.PendingTags<?>> pendingTags = TagLoader.loadTagsForExistingRegistries(resources, statics);
        List<HolderLookup.RegistryLookup<?>> context = TagLoader.buildUpdatedLookups(statics, pendingTags);
        RegistryAccess.Frozen registries = RegistryDataLoader.load(resources, context, RegistryDataLoader.WORLD_REGISTRIES, Runnable::run).join();
        pendingTags.forEach(Registry.PendingTags::apply);
        return registries;
    }

    ProtoChunk newChunk(ChunkPos pos) {
        return new ProtoChunk(pos, UpgradeData.EMPTY, height, containers, null);
    }

    /** A chunk after the biomes stage (`createBiomes`), made once for each position. */
    ChunkAccess biomeChunk(ChunkPos pos) {
        ChunkAccess chunk = biomeChunks.get(pos);
        ProtoChunk made;
        if (chunk == null) {
            made = newChunk(pos);
            withBiomes(made);
            chunk = made;
            biomeChunks.put(pos, chunk);
        }
        return chunk;
    }

    /** The biomes stage: `createBiomes`, then the status that lets the chunk give its biomes. */
    void withBiomes(ProtoChunk chunk) {
        generator.createBiomes(randomState, Blender.empty(), null, chunk).join();
        chunk.setPersistedStatus(ChunkStatus.BIOMES);
    }

    NoiseChunk noiseChunk(ChunkPos pos, Beardifier beardifier) {
        NoiseSettings noise = settings.noiseSettings().clampToHeightAccessor(height);
        DensityVolume volume = new DensityVolume(16, noise.height(), 16, pos.getMinBlockX(), noise.minY(), pos.getMinBlockZ());
        return new NoiseChunk(randomState, beardifier, settings, fluidPicker, Blender.empty(), volume);
    }

    void dumpChunk(ChunkPos pos, PrintWriter out) throws Exception {
        ChunkAccess biomes = biomeChunk(pos);
        Palette biomePalette = new Palette();
        for (int qy = height.getMinY() >> 2; qy <= height.getMaxY() >> 2; qy++)
            for (int qz = 0; qz < 4; qz++)
                for (int qx = 0; qx < 4; qx++)
                    biomePalette.add(biomes.getNoiseBiome(pos.getMinBlockX() / 4 + qx, qy, pos.getMinBlockZ() / 4 + qz).unwrapKey().orElseThrow().identifier().toString());
        biomePalette.write(out, pos, "biomes");

        Set<Holder<Biome>> possibleBiomes = new HashSet<>();
        for (int dz = -1; dz <= 1; dz++)
            for (int dx = -1; dx <= 1; dx++)
                biomeChunk(new ChunkPos(pos.x() + dx, pos.z() + dz)).collectBiomesInPalette(possibleBiomes);

        ProtoChunk chunk = newChunk(pos);
        withBiomes(chunk);
        MaterialRule rule = settings.materialRule().value();
        try (NoiseChunk noise = noiseChunk(pos, Beardifier.EMPTY)) {
            doFill.invoke(generator, noise, chunk);
            writeBlocks(chunk, pos, "noise", out);
            buildSurface.invoke(generator, chunk, noise, randomState, biomeManager, possibleBiomes, rule);
            writeBlocks(chunk, pos, "surface", out);
            generateCarvers.invoke(generator, chunk, Blender.empty(), noise, randomState, biomeManager, null, rule);
            writeBlocks(chunk, pos, "carvers", out);
        }
    }

    void writeBlocks(ChunkAccess chunk, ChunkPos pos, String stage, PrintWriter out) {
        Palette palette = new Palette();
        Map<BlockState, String> names = new HashMap<>();
        BlockPos.MutableBlockPos at = new BlockPos.MutableBlockPos();
        for (int y = height.getMinY(); y <= height.getMaxY(); y++)
            for (int z = 0; z < 16; z++)
                for (int x = 0; x < 16; x++) {
                    BlockState state = chunk.getBlockState(at.set(pos.getMinBlockX() + x, y, pos.getMinBlockZ() + z));
                    palette.add(names.computeIfAbsent(state, BlockStateParser::serialize));
                }
        palette.write(out, pos, stage);
    }

    void dumpFossil(PrintWriter out, ChunkPos pos, BoundingBox box) throws Exception {
        ProtoChunk chunk = newChunk(pos);
        withBiomes(chunk);
        // forStructuresInChunk expands the union of the piece and junction bounds.
        Beardifier beardifier = new Beardifier(List.of(new Beardifier.Rigid(box, TerrainAdjustment.BEARD_THIN, 0)), List.of(), box.inflatedBy(24));
        try (NoiseChunk noise = noiseChunk(pos, beardifier)) {
            doFill.invoke(generator, noise, chunk);
            writeBlocks(chunk, pos, "noise", out);
        }
    }

    static String biomeName(Holder<Biome> biome) {
        return biome.unwrapKey().orElseThrow().identifier().toString();
    }

    /** The Nether preset in registration order and its choices at quantized boundaries. */
    void dumpNetherClimate(PrintWriter out) {
        var preset = registries.lookupOrThrow(Registries.MULTI_NOISE_BIOME_SOURCE_PARAMETER_LIST)
            .getOrThrow(MultiNoiseBiomeSourceParameterLists.NETHER).value().parameters();
        for (var entry : preset.values()) {
            var p = entry.getFirst();
            out.print("parameter " + biomeName(entry.getSecond()));
            for (var range : List.of(p.temperature(), p.humidity(), p.continentalness(), p.erosion(), p.depth(), p.weirdness()))
                out.print(" " + range.min() + " " + range.max());
            out.println(" " + p.offset());
        }
        var list = new Climate.ParameterList<>(preset.values());
        int[][] boundaryPoints = {
            {2000, 0}, {2001, 0}, {2000, 0}, {1999, 0}, {2000, 0},
            {0, -2501}, {0, -2500}, {0, -2499}, {0, -2500},
            {0, 3906}, {0, 3907}, {-2806, 0}, {-2807, 0},
        };
        for (int[] point : boundaryPoints) {
            var target = new Climate.TargetPoint(point[0], point[1], 0, 0, 0, 0);
            out.println("boundary " + point[0] + " " + point[1] + " " + biomeName(list.findValue(target)));
        }
    }

    void dumpNetherLookups(PrintWriter out, ChunkPos pos) {
        int[][] offsets = {{0, 0}, {3, 7}, {4, 8}, {8, 4}, {12, 11}, {15, 15}};
        for (int[] offset : offsets) {
            int x = pos.getMinBlockX() + offset[0];
            int z = pos.getMinBlockZ() + offset[1];
            var column = generator.getBaseColumn(x, z, height, randomState);
            out.print("column " + x + " " + z);
            int minY = settings.noiseSettings().minY();
            for (int y = minY; y < minY + settings.noiseSettings().height(); y++)
                out.print(" " + Block.getId(column.getBlock(y)));
            out.println();
        }
        for (int z = 0; z < 16; z += 3)
            for (int x = 0; x < 16; x += 3)
                for (int y : new int[] {0, 31, 32, 127, 128, 255}) {
                    BlockPos at = new BlockPos(pos.getMinBlockX() + x, y, pos.getMinBlockZ() + z);
                    out.println("zoom " + at.getX() + " " + y + " " + at.getZ() + " " + biomeName(biomeManager.getBiome(at)));
                }
    }

    /** The probe values of the dimension's density functions and router. */
    void dumpProbes(PrintWriter out) {
        Map<String, DensityFunction> functions = new TreeMap<>();
        registries.lookupOrThrow(Registries.DENSITY_FUNCTION).listElements().forEach(h -> {
            String path = h.key().identifier().getPath();
            if (nether ? path.startsWith("nether/") : path.startsWith("overworld/") || Set.of("shift_x", "shift_z", "y", "zero").contains(path))
                functions.put(h.key().identifier().toString(), h.value());
        });
        NoiseRouter router = settings.noiseRouter();
        functions.put("router/temperature", router.temperature());
        functions.put("router/vegetation", router.vegetation());
        functions.put("router/continents", router.continents());
        functions.put("router/erosion", router.erosion());
        functions.put("router/depth", router.depth());
        functions.put("router/ridges", router.ridges());
        functions.put("router/chunk_surface_level", router.chunkSurfaceLevel());
        functions.put("router/final_density", router.finalDensity());
        settings.aquifers().ifPresent(aquifer -> {
            functions.put("aquifer/barrier", aquifer.barrierNoise());
            functions.put("aquifer/fluid_level_floodedness", aquifer.fluidLevelFloodednessNoise());
            functions.put("aquifer/fluid_level_spread", aquifer.fluidLevelSpreadNoise());
            functions.put("aquifer/lava", aquifer.lavaNoise());
            functions.put("aquifer/exclusion", aquifer.exclusion());
            functions.put("aquifer/surface_level", aquifer.surfaceLevel());
        });

        for (int[] p : nether ? NETHER_PROBE_POINTS : PROBE_POINTS) {
            ChunkPos pos = new ChunkPos(Math.floorDiv(p[0], 16), Math.floorDiv(p[2], 16));
            try (NoiseChunk noise = noiseChunk(pos, Beardifier.EMPTY)) {
                DensityVolume volume = noise.volume();
                boolean inVolume = p[1] >= settings.noiseSettings().minY()
                    && p[1] < settings.noiseSettings().minY() + settings.noiseSettings().height();
                for (Map.Entry<String, DensityFunction> e : functions.entrySet()) {
                    float point = randomState.sampleBlockValueUncached(e.getValue(), p[0], p[1], p[2]);
                    String filled = "-";
                    if (inVolume) {
                        try (ScopedDensityBuffer buffer = noise.cachingSamplers().get(e.getValue()).sampleVolume(volume)) {
                            filled = Integer.toString(Float.floatToRawIntBits(buffer.get(volume.indexOfBlock(p[0], p[1], p[2]))));
                        }
                    }
                    out.println("probe " + e.getKey() + " " + p[0] + " " + p[1] + " " + p[2] + " " + Float.floatToRawIntBits(point) + " " + filled);
                }
            }
        }
    }

    /** The entries of one record, with a palette in the order of first use. */
    static class Palette {
        final Map<String, Integer> ids = new LinkedHashMap<>();
        final List<Integer> data = new ArrayList<>();

        void add(String entry) {
            data.add(ids.computeIfAbsent(entry, e -> ids.size()));
        }

        void write(PrintWriter out, ChunkPos pos, String stage) {
            out.println("chunk " + pos.x() + " " + pos.z() + " " + stage);
            out.println("palette " + String.join(" ", ids.keySet()));
            StringBuilder s = new StringBuilder("data");
            int i = 0;
            while (i < data.size()) {
                int value = data.get(i);
                int run = 1;
                while (i + run < data.size() && data.get(i + run) == value) run++;
                s.append(' ').append(value);
                if (run > 1) s.append('*').append(run);
                i += run;
            }
            out.println(s);
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 4 && args.length != 12) {
            System.err.println("usage: StageDump <seed> <overworld|the_nether> <chunk list file> <output folder> [fossil chunkX chunkZ minX minY minZ maxX maxY maxZ]");
            System.exit(2);
        }
        long seed = Long.parseLong(args[0]);
        boolean nether = switch (args[1]) {
            case "the_nether" -> true;
            case "overworld" -> false;
            default -> throw new IllegalArgumentException("Unknown dimension " + args[1]);
        };
        List<ChunkPos> chunks = new ArrayList<>();
        for (String line : Files.readAllLines(Path.of(args[2]))) {
            String[] parts = line.trim().split("\\s+");
            if (parts.length == 2) chunks.add(new ChunkPos(Integer.parseInt(parts[0]), Integer.parseInt(parts[1])));
        }
        Path outDir = Path.of(args[3]);
        Files.createDirectories(outDir);

        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        StageDump dump = new StageDump(seed, nether);
        try (PrintWriter out = new PrintWriter(Files.newBufferedWriter(outDir.resolve("probes.txt.tmp"), StandardCharsets.UTF_8))) {
            out.println("# StageDump " + SharedConstants.getCurrentVersion().name() + " seed " + seed);
            out.println("# dimension minecraft:" + args[1]);
            dump.dumpProbes(out);
        }
        try (PrintWriter out = new PrintWriter(Files.newBufferedWriter(outDir.resolve("stages.txt.tmp"), StandardCharsets.UTF_8))) {
            out.println("# StageDump " + SharedConstants.getCurrentVersion().name() + " seed " + seed);
            out.println("# dimension minecraft:" + args[1]);
            for (ChunkPos pos : chunks) dump.dumpChunk(pos, out);
        }
        if (nether) {
            try (PrintWriter out = new PrintWriter(Files.newBufferedWriter(outDir.resolve("nether_lookups.txt.tmp"), StandardCharsets.UTF_8))) {
                dump.dumpNetherClimate(out);
                for (ChunkPos pos : chunks) dump.dumpNetherLookups(out, pos);
            }
            Files.move(outDir.resolve("nether_lookups.txt.tmp"), outDir.resolve("nether_lookups.txt"), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        }
        if (args.length == 12) {
            if (!nether) throw new IllegalArgumentException("Fossil terrain adaptation requires the Nether");
            int[] a = Arrays.stream(args, 4, 12).mapToInt(Integer::parseInt).toArray();
            try (PrintWriter out = new PrintWriter(Files.newBufferedWriter(outDir.resolve("fossil.txt"), StandardCharsets.UTF_8))) {
                out.println("# dimension minecraft:the_nether");
                dump.dumpFossil(out, new ChunkPos(a[0], a[1]), new BoundingBox(a[2], a[3], a[4], a[5], a[6], a[7]));
            }
        }
        // Rename at the end, so that a stopped run does not leave a file that looks complete.
        Files.move(outDir.resolve("probes.txt.tmp"), outDir.resolve("probes.txt"), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        Files.move(outDir.resolve("stages.txt.tmp"), outDir.resolve("stages.txt"), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        System.out.println("StageDump: " + chunks.size() + " chunks, seed " + seed);
        System.exit(0);
    }
}
