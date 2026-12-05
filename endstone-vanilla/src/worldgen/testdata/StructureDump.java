// Writes the vanilla 26.3 structure starts of a square of chunks, for the Overworld, Nether, and End.
// The `worldgen_reference` testbed compiles this file with StageDump.java and runs it with the
// classes of the vanilla server jar (no server runs):
//   java -cp <classpath>;. StructureDump <seed> <overworld radius> <nether radius> <end radius> <output file>
//
// For each chunk from -radius to radius (in chunks) and each structure set of the dimension, it
// does what `ChunkGenerator.createStructures` does for a new chunk (there are no starts yet): if
// the chunk is a placement chunk of the set, it tries the structures of the set in the order of the
// weighted selection, until one gives a valid start. Each try is one line:
//   try <dimension> <chunk x> <chunk z> <structure> <result>
// The result is one of:
//   none                                    findGenerationPoint gave no stub
//   biome <x> <y> <z>                       the stub position is not in a valid biome
//   empty <x> <y> <z>                       the stub gave no pieces
//   valid <x> <y> <z> <min x> <min y> <min z> <max x> <max y> <max z>
// The position is the stub position. The box is the box of the pieces (`calculateBoundingBox`,
// without `adjustBoundingBox`).
//
// For each dimension, it first writes the area and the chunk of each concentric rings placement:
//   area <dimension> <radius>
//   ring <dimension> <set> <index> <chunk x> <chunk z>
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderGetter;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.util.datafix.DataFixers;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.biome.BiomeSource;
import net.minecraft.world.level.biome.Climate;
import net.minecraft.world.level.biome.MultiNoiseBiomeSource;
import net.minecraft.world.level.biome.MultiNoiseBiomeSourceParameterLists;
import net.minecraft.world.level.biome.TheEndBiomeSource;
import net.minecraft.world.level.chunk.ChunkGeneratorStructureState;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.level.levelgen.structure.Structure;
import net.minecraft.world.level.levelgen.structure.StructureSet;
import net.minecraft.world.level.levelgen.structure.StructureStart;
import net.minecraft.world.level.levelgen.structure.pieces.PiecesContainer;
import net.minecraft.world.level.levelgen.structure.pieces.StructurePiecesBuilder;
import net.minecraft.world.level.levelgen.structure.placement.ConcentricRingsStructurePlacement;
import net.minecraft.world.level.levelgen.structure.placement.StructurePlacement;
import net.minecraft.world.level.levelgen.structure.templatesystem.StructureTemplateManager;
import net.minecraft.world.level.storage.LevelStorageSource;

public class StructureDump {
    /** `Structure.findGenerationPoint` is protected. */
    static final java.lang.reflect.Method FIND_GENERATION_POINT;
    static {
        try {
            FIND_GENERATION_POINT = Structure.class.getDeclaredMethod("findGenerationPoint", Structure.GenerationContext.class);
            FIND_GENERATION_POINT.setAccessible(true);
        } catch (NoSuchMethodException e) {
            throw new ExceptionInInitializerError(e);
        }
    }

    final long seed;
    final RegistryAccess.Frozen registries;
    /** The world registries and the static registries: some structure pieces read the block registry. */
    final RegistryAccess.Frozen allRegistries;
    final StructureTemplateManager templates;

    StructureDump(long seed, Path work) throws Exception {
        this.seed = seed;
        registries = StageDump.loadWorldRegistries();
        allRegistries = new RegistryAccess.ImmutableRegistryAccess(java.util.stream.Stream.concat(
            RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY).registries(), registries.registries())).freeze();
        MultiPackResourceManager resources = new MultiPackResourceManager(PackType.SERVER_DATA, List.of(ServerPacksSource.createVanillaPackSource().fullResources()));
        LevelStorageSource.LevelStorageAccess storage = LevelStorageSource.createDefault(work).createAccess("structure_dump");
        templates = new StructureTemplateManager(resources, storage, DataFixers.getDataFixer(), BuiltInRegistries.BLOCK);
    }

    void dumpDimension(PrintWriter out, String dimension, NoiseBasedChunkGenerator generator, BiomeSource biomeSource, NoiseGeneratorSettings settings, LevelHeightAccessor height, int radius) {
        RandomState randomState = RandomState.create(registries.lookupOrThrow(Registries.NOISE), seed, settings);
        ChunkGeneratorStructureState state = ChunkGeneratorStructureState.createForNormal(randomState, seed, new ChunkPos(0, 0), biomeSource, registries.lookupOrThrow(Registries.STRUCTURE_SET));
        var structureNames = registries.lookupOrThrow(Registries.STRUCTURE);
        var setNames = registries.lookupOrThrow(Registries.STRUCTURE_SET);
        out.println("area " + dimension + " " + radius);
        for (Holder<StructureSet> set : state.possibleStructureSets()) {
            if (set.value().placement() instanceof ConcentricRingsStructurePlacement rings) {
                List<ChunkPos> positions = state.getRingPositionsFor(rings);
                String name = setNames.getResourceKey(set.value()).orElseThrow().identifier().toString();
                for (int i = 0; i < positions.size(); i++) {
                    out.println("ring " + dimension + " " + name + " " + i + " " + positions.get(i).x() + " " + positions.get(i).z());
                }
            }
        }
        Climate.Sampler climate = randomState.createClimateSampler(net.minecraft.world.level.levelgen.densityfunction.SamplerContext.builder().enableCaches().build());
        for (int cx = -radius; cx <= radius; cx++) {
            for (int cz = -radius; cz <= radius; cz++) {
                ChunkPos pos = new ChunkPos(cx, cz);
                for (Holder<StructureSet> set : state.possibleStructureSets()) {
                    StructurePlacement placement = set.value().placement();
                    if (!placement.isStructureChunk(state, cx, cz)) continue;
                    List<StructureSet.StructureSelectionEntry> structures = set.value().structures();
                    if (structures.size() == 1) {
                        tryStructure(out, dimension, structures.get(0), generator, biomeSource, climate, randomState, pos, height, structureNames);
                        continue;
                    }
                    List<StructureSet.StructureSelectionEntry> options = new ArrayList<>(structures);
                    WorldgenRandom random = new WorldgenRandom(new LegacyRandomSource(0L));
                    random.setLargeFeatureSeed(seed, cx, cz);
                    int total = 0;
                    for (var option : options) total += option.weight();
                    while (!options.isEmpty()) {
                        int choice = random.nextInt(total);
                        int index = 0;
                        for (var option : options) {
                            choice -= option.weight();
                            if (choice < 0) break;
                            index++;
                        }
                        var selected = options.get(index);
                        if (tryStructure(out, dimension, selected, generator, biomeSource, climate, randomState, pos, height, structureNames)) break;
                        options.remove(index);
                        total -= selected.weight();
                    }
                }
            }
        }
    }

    boolean tryStructure(PrintWriter out, String dimension, StructureSet.StructureSelectionEntry entry, NoiseBasedChunkGenerator generator, BiomeSource biomeSource, Climate.Sampler climate, RandomState randomState, ChunkPos pos, LevelHeightAccessor height, net.minecraft.core.HolderLookup.RegistryLookup<Structure> names) {
        Structure structure = entry.structure().value();
        String name = entry.structure().unwrapKey().orElseThrow().identifier().toString();
        Structure.GenerationContext context = new Structure.GenerationContext(allRegistries, generator, biomeSource, climate, randomState, templates, seed, pos, height, structure.biomes()::contains);
        String prefix = "try " + dimension + " " + pos.x() + " " + pos.z() + " " + name + " ";
        Optional<Structure.GenerationStub> stub;
        try {
            stub = (Optional<Structure.GenerationStub>) FIND_GENERATION_POINT.invoke(structure, context);
        } catch (ReflectiveOperationException e) {
            throw new RuntimeException(e);
        }
        if (stub.isEmpty()) {
            out.println(prefix + "none");
            return false;
        }
        BlockPos at = stub.get().position();
        String position = at.getX() + " " + at.getY() + " " + at.getZ();
        if (!context.isValidBiome(stub.get())) {
            out.println(prefix + "biome " + position);
            return false;
        }
        StructurePiecesBuilder builder = stub.get().getPiecesBuilder();
        PiecesContainer pieces = builder.build();
        StructureStart start = new StructureStart(structure, pos, 0, pieces);
        if (!start.isValid()) {
            out.println(prefix + "empty " + position);
            return false;
        }
        BoundingBox box = pieces.calculateBoundingBox();
        out.println(prefix + "valid " + position + " " + box.minX() + " " + box.minY() + " " + box.minZ() + " " + box.maxX() + " " + box.maxY() + " " + box.maxZ());
        return true;
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 5) {
            System.err.println("usage: StructureDump <seed> <overworld radius> <nether radius> <end radius> <output file>");
            System.exit(2);
        }
        long seed = Long.parseLong(args[0]);
        int overworldRadius = Integer.parseInt(args[1]);
        int netherRadius = Integer.parseInt(args[2]);
        int endRadius = Integer.parseInt(args[3]);
        Path outFile = Path.of(args[4]);
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Path work = Files.createTempDirectory("structure_dump");
        StructureDump dump = new StructureDump(seed, work);
        Path tmp = outFile.resolveSibling(outFile.getFileName() + ".tmp");
        try (PrintWriter out = new PrintWriter(Files.newBufferedWriter(tmp, StandardCharsets.UTF_8))) {
            out.println("# StructureDump " + SharedConstants.getCurrentVersion().name() + " seed " + seed);
            HolderGetter<Biome> biomes = dump.registries.lookupOrThrow(Registries.BIOME);
            var noiseSettings = dump.registries.lookupOrThrow(Registries.NOISE_SETTINGS);

            Holder<NoiseGeneratorSettings> overworldSettings = noiseSettings.getOrThrow(NoiseGeneratorSettings.OVERWORLD);
            MultiNoiseBiomeSource overworldBiomes = MultiNoiseBiomeSource.createFromPreset(
                dump.registries.lookupOrThrow(Registries.MULTI_NOISE_BIOME_SOURCE_PARAMETER_LIST).getOrThrow(MultiNoiseBiomeSourceParameterLists.OVERWORLD));
            dump.dumpDimension(out, "overworld", new NoiseBasedChunkGenerator(overworldBiomes, overworldSettings), overworldBiomes, overworldSettings.value(), LevelHeightAccessor.create(-64, 384), overworldRadius);

            Holder<NoiseGeneratorSettings> netherSettings = noiseSettings.getOrThrow(NoiseGeneratorSettings.NETHER);
            MultiNoiseBiomeSource netherBiomes = MultiNoiseBiomeSource.createFromPreset(
                dump.registries.lookupOrThrow(Registries.MULTI_NOISE_BIOME_SOURCE_PARAMETER_LIST).getOrThrow(MultiNoiseBiomeSourceParameterLists.NETHER));
            dump.dumpDimension(out, "the_nether", new NoiseBasedChunkGenerator(netherBiomes, netherSettings), netherBiomes, netherSettings.value(), LevelHeightAccessor.create(0, 256), netherRadius);

            Holder<NoiseGeneratorSettings> endSettings = noiseSettings.getOrThrow(NoiseGeneratorSettings.END);
            TheEndBiomeSource endBiomes = TheEndBiomeSource.create(biomes);
            dump.dumpDimension(out, "the_end", new NoiseBasedChunkGenerator(endBiomes, endSettings), endBiomes, endSettings.value(), LevelHeightAccessor.create(0, 256), endRadius);
        }
        Files.move(tmp, outFile, java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        System.out.println("StructureDump: seed " + seed);
        System.exit(0);
    }
}
