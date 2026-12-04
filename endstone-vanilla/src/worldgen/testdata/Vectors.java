// Prints the reference values in vectors_26.3.txt from the vanilla 26.3 classes.
// Compile and run it with the 26.3 client jar and its libraries on the class path:
//   javac -encoding UTF-8 -cp <classpath> Vectors.java && java -cp <classpath>;. Vectors > vectors_26.3.txt
// The noise lines need the vanilla registries, so this starts the vanilla bootstrap. The bootstrap
// writes its log to stderr, so stdout has only the vectors.
import java.util.ArrayList;
import java.util.List;
import net.minecraft.SharedConstants;
import net.minecraft.core.Holder;
import net.minecraft.core.HolderGetter;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.Bootstrap;
import net.minecraft.util.BoundedFloatFunction;
import net.minecraft.util.CubicSpline;
import net.minecraft.util.Interval;
import net.minecraft.util.Mth;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.biome.BiomeManager;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.DensityBuffer;
import net.minecraft.world.level.levelgen.densityfunction.DensityFunction;
import net.minecraft.world.level.levelgen.densityfunction.DensityFunctions;
import net.minecraft.world.level.levelgen.densityfunction.DensitySampler;
import net.minecraft.world.level.levelgen.densityfunction.DensityVolume;
import net.minecraft.world.level.levelgen.densityfunction.SamplerContext;
import net.minecraft.world.level.levelgen.densityfunction.generator.NoiseFunction;
import net.minecraft.world.level.levelgen.densityfunction.generator.ShiftNoiseFunction;
import net.minecraft.world.level.levelgen.synth.Noise;
import net.minecraft.world.level.levelgen.synth.NormalNoise;
import net.minecraft.world.level.levelgen.synth.PerlinNoise;

public class Vectors {
    /** The real stdout: the vanilla bootstrap sends System.out to its log. */
    static final java.io.PrintStream OUT = System.out;

    static void dump(String name, RandomSource r) {
        StringBuilder s = new StringBuilder(name + ":");
        s.append(" int=").append(r.nextInt());
        s.append(" int100=").append(r.nextInt(100));
        s.append(" int7=").append(r.nextInt(7));
        s.append(" intbig=").append(r.nextInt(1 << 30 | 12345));
        s.append(" long=").append(r.nextLong());
        s.append(" bool=").append(r.nextBoolean());
        s.append(" float=").append(Float.floatToRawIntBits(r.nextFloat()));
        s.append(" double=").append(Double.doubleToRawLongBits(r.nextDouble()));
        s.append(" gauss=").append(Double.doubleToRawLongBits(r.nextGaussian()));
        s.append(" gauss2=").append(Double.doubleToRawLongBits(r.nextGaussian()));
        r.consumeCount(5);
        s.append(" after5=").append(r.nextInt());
        s.append(" between=").append(r.nextIntBetweenInclusive(-5, 9));
        RandomSource f = r.fork();
        s.append(" fork=").append(f.nextLong());
        s.append(" afterfork=").append(r.nextLong());
        PositionalRandomFactory p = r.forkPositional();
        s.append(" at=").append(p.at(12, -64, -300).nextLong());
        s.append(" hash=").append(p.fromHashOf("minecraft:offset").nextLong());
        s.append(" fromseed=").append(p.fromSeed(-77L).nextLong());
        OUT.println(s);
    }

    /** Points for the noise samplers: zero, fractions, negative values, and values near and past the wrap at 2^24. */
    static final double[][] POINTS = {
        {0, 0, 0}, {0.5, -0.25, 1.75}, {-0.001, 2.5, -7.5}, {123.456, -64.0, -9876.5}, {-7500000.0, 80.0, 7500000.0},
        {16777215.9, 3.0, -16777216.5}, {1.0e8, -1.0e8, 5.0e7}, {-33554432.25, 0.125, 33554431.75},
    };
    /** A volume with steps, negative and positive corners. */
    static final DensityVolume VOLUME = new DensityVolume(3, 5, 2, -17, -64, 30000, 4, 8, 4);
    static final double VOLUME_XZ_SCALE = 0.7;
    static final double VOLUME_Y_SCALE = 0.3;
    /** The block points of the density function noises. */
    static final int[][] BLOCKS = {{0, 0, 0}, {-1, -64, -1}, {15, 319, 15}, {-593, 100, 830}, {2885, -40, -3678}, {-16000, 70, -16000}, {123456, 200, -654321}};
    static final DensityVolume BLOCK_VOLUME = new DensityVolume(4, 6, 3, -37, -64, 101, 1, 8, 4);

    static String bits(float f) {
        return Integer.toString(Float.floatToRawIntBits(f));
    }

    /** `point=` the 3D values at POINTS, `flat=` the 2D values, `volume=` addToVolume over VOLUME (amplitude 1.5). */
    static String noiseValues(Noise noise) {
        List<String> point = new ArrayList<>();
        List<String> flat = new ArrayList<>();
        for (double[] p : POINTS) {
            point.add(bits(noise.get(p[0], p[1], p[2])));
            flat.add(bits(noise.get(p[0], p[2])));
        }
        DensityBuffer buffer = DensityBuffer.createUnpooled(VOLUME.size());
        buffer.fill(0.0F);
        noise.addToVolume(buffer, VOLUME, VOLUME_XZ_SCALE, VOLUME_Y_SCALE, 1.5F);
        List<String> volume = new ArrayList<>();
        for (int i = 0; i < VOLUME.size(); i++) volume.add(bits(buffer.get(i)));
        return "point=" + String.join(",", point) + " flat=" + String.join(",", flat) + " volume=" + String.join(",", volume);
    }

    /** `point=` sampleValue at BLOCKS, `volume=` sampleVolume over BLOCK_VOLUME. */
    static String samplerValues(DensitySampler sampler) {
        List<String> point = new ArrayList<>();
        for (int[] b : BLOCKS) point.add(bits(sampler.sampleValue(SamplerContext.EMPTY_UNCACHED, b[0], b[1], b[2])));
        DensityBuffer buffer = DensityBuffer.createUnpooled(BLOCK_VOLUME.size());
        sampler.sampleVolume(SamplerContext.EMPTY_UNCACHED, buffer, BLOCK_VOLUME);
        List<String> volume = new ArrayList<>();
        for (int i = 0; i < BLOCK_VOLUME.size(); i++) volume.add(bits(buffer.get(i)));
        return "point=" + String.join(",", point) + " volume=" + String.join(",", volume);
    }

    /** A spline coordinate that takes one value of the input point. */
    record Coordinate(int index) implements BoundedFloatFunction<float[]> {
        public float apply(float[] point) {
            return point[index];
        }

        public Interval range() {
            return Interval.INFINITE;
        }
    }

    /** A spline with nested splines, derivatives, and a value transformer, like the TerrainProvider splines. */
    static CubicSpline<Coordinate> testSpline() {
        Coordinate c0 = new Coordinate(0);
        Coordinate c1 = new Coordinate(1);
        CubicSpline<Coordinate> inner = CubicSpline.builder(c1)
            .addPoint(-0.85F, 0.38F, 0.5F)
            .addPoint(-0.2F, -0.1F)
            .addPoint(0.45F, 0.12F, -1.25F)
            .build();
        CubicSpline<Coordinate> innerTransformed = CubicSpline.builder(c1, v -> v * 1.5F - 0.03F)
            .addPoint(-1.0F, 0.1F)
            .addPoint(0.0F, 0.6F, 2.0F)
            .addPoint(0.7F, 0.25F, 0.0F)
            .build();
        return CubicSpline.builder(c0)
            .addPoint(-1.1F, 0.044F)
            .addPoint(-1.02F, -0.2222F)
            .addPoint(-0.51F, -0.2222F, 0.3F)
            .addPoint(-0.44F, inner)
            .addPoint(-0.18F, -0.12F, -0.7F)
            .addPoint(0.03F, innerTransformed)
            .addPoint(0.55F, 0.9F, 0.25F)
            .build();
    }

    static void noiseVectors() {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        HolderLookup.Provider registries = VanillaRegistries.createWorldLookup();
        HolderGetter<NormalNoise> noises = registries.lookupOrThrow(Registries.NOISE);
        long[] seeds = {0L, 12345L, -4172144997902289642L};
        for (long seed : seeds) {
            OUT.println("perlin " + seed + ": " + noiseValues(new PerlinNoise(new XoroshiroRandomSource(seed))));
            OUT.println("perlinlegacy " + seed + ": " + noiseValues(new PerlinNoise(new LegacyRandomSource(seed))));
        }
        for (long seed : new long[]{0L, 12345L}) {
            PositionalRandomFactory root = WorldgenRandom.Algorithm.XOROSHIRO.newInstance(seed).forkPositional();
            registries.lookupOrThrow(Registries.NOISE).listElements().sorted((x, y) -> x.key().identifier().toString().compareTo(y.key().identifier().toString())).forEach(h -> {
                Noise noise = Noises.instantiate(noises, root, h.key());
                OUT.println("normal " + seed + " " + h.key().identifier() + ": " + noiseValues(noise));
            });
            for (ResourceKey<NormalNoise> key : List.of(Noises.TEMPERATURE_NETHER, Noises.VEGETATION_NETHER)) {
                long offset = key == Noises.TEMPERATURE_NETHER ? 0L : 1L;
                Noise noise = noises.getOrThrow(key).value().createForLegacyNetherBiome(new LegacyRandomSource(seed + offset));
                OUT.println("nether " + seed + " " + key.identifier() + ": " + noiseValues(noise));
            }

            DensityFunction.CompileContext context = new DensityFunction.CompileContext() {
                public Noise createNoiseSampler(Holder<NormalNoise> parameters) {
                    return Noises.instantiate(noises, root, parameters.unwrapKey().orElseThrow());
                }

                public RandomSource createRandom(Identifier name) {
                    return root.fromHashOf(name);
                }

                public RandomSource createEndIslandRandom() {
                    return new LegacyRandomSource(seed);
                }
            };
            Holder<NormalNoise> offset = noises.getOrThrow(Noises.SHIFT);
            DensityFunction shiftA = new ShiftNoiseFunction.ShiftA(offset);
            DensityFunction shiftB = new ShiftNoiseFunction.ShiftB(offset);
            DensityFunction shift = new ShiftNoiseFunction.Shift(offset);
            List<Object[]> functions = List.of(
                new Object[]{"shift_a", shiftA},
                new Object[]{"shift_b", shiftB},
                new Object[]{"shift", shift},
                new Object[]{"plain", new NoiseFunction(noises.getOrThrow(Noises.AQUIFER_BARRIER), 1.0, 0.5, DensityFunctions.zero(), DensityFunctions.zero(), DensityFunctions.zero())},
                new Object[]{"shifted_xz", new NoiseFunction(noises.getOrThrow(Noises.TEMPERATURE), 0.25, 0.0, shiftA, DensityFunctions.zero(), shiftB)},
                new Object[]{"shifted_xyz", new NoiseFunction(noises.getOrThrow(Noises.CAVE_CHEESE), 0.6666666666666666, 1.5, shiftA, shift, shiftB)});
            for (Object[] f : functions) {
                OUT.println("dfnoise " + seed + " " + f[0] + ": " + samplerValues(((DensityFunction) f[1]).compileSampler(context)));
            }
        }

        CubicSpline<Coordinate> spline = testSpline();
        float[] c0s = {-2.0F, -1.1F, -1.05F, -1.02F, -0.7F, -0.51F, -0.47F, -0.44F, -0.3F, -0.18F, -0.05F, 0.03F, 0.2F, 0.55F, 0.8F};
        float[] c1s = {-1.5F, -0.85F, -0.5F, -0.2F, 0.0F, 0.3F, 0.45F, 0.7F, 1.2F};
        StringBuilder s = new StringBuilder("spline:");
        for (float c0 : c0s)
            for (float c1 : c1s)
                s.append(' ').append(bits(CubicSpline.sample(spline, new float[]{c0, c1})));
        OUT.println(s);
    }

    public static void main(String[] a) {
        long[] seeds = {0L, 1L, -1L, 12345L, -4172144997902289642L, Long.MIN_VALUE, Long.MAX_VALUE};
        for (long seed : seeds) {
            dump("legacy " + seed, new LegacyRandomSource(seed));
            dump("xoro " + seed, new XoroshiroRandomSource(seed));
            RandomSupport.Seed128bit u = RandomSupport.upgradeSeedTo128bit(seed);
            OUT.println("upgrade " + seed + ": " + u.seedLo() + " " + u.seedHi());
            OUT.println("stafford " + seed + ": " + RandomSupport.mixStafford13(seed));
            OUT.println("obfuscate " + seed + ": " + BiomeManager.obfuscateSeed(seed));
            WorldgenRandom w = new WorldgenRandom(new XoroshiroRandomSource(RandomSupport.generateUniqueSeed()));
            long deco = w.setDecorationSeed(seed, -96, 160);
            w.setFeatureSeed(deco, 3, 9);
            long feat = w.nextLong();
            WorldgenRandom wl = new WorldgenRandom(new LegacyRandomSource(0L));
            long decoL = wl.setDecorationSeed(seed, -96, 160);
            wl.setFeatureSeed(decoL, 3, 9);
            long featL = wl.nextLong();
            wl.setLargeFeatureSeed(seed, -7, 12);
            long large = wl.nextLong();
            wl.setLargeFeatureWithSalt(seed, -7, 12, 10387312);
            long salt = wl.nextInt(24);
            int count = wl.getCount();
            long slime = WorldgenRandom.seedSlimeChunk(-3, 5, seed, 987234911L).nextInt(10);
            double wgauss = wl.nextGaussian();
            OUT.println("worldgen " + seed + ": " + deco + " " + feat + " " + decoL + " " + featL + " " + large + " " + salt + " " + count + " " + slime + " " + Double.doubleToRawLongBits(wgauss));
            for (String h : new String[]{"minecraft:temperature", "minecraft:aquifer", "minecraft:ore"}) {
                PositionalRandomFactory root = WorldgenRandom.Algorithm.XOROSHIRO.newInstance(seed).forkPositional();
                OUT.println("state " + seed + " " + h + ": " + root.fromHashOf(h).forkPositional().at(1, 2, 3).nextLong());
            }
            OUT.println("noise " + seed + ": " + WorldgenRandom.Algorithm.XOROSHIRO.newInstance(seed).forkPositional().fromHashOf("minecraft:temperature").nextLong()
                + " " + WorldgenRandom.Algorithm.LEGACY.newInstance(seed).forkPositional().fromHashOf("minecraft:temperature").nextLong());
        }
        OUT.println("getseed: " + Mth.getSeed(0, 0, 0) + " " + Mth.getSeed(12, -64, -300) + " " + Mth.getSeed(-30000000, 320, 30000000));
        String[] texts = {"", "   ", "\t\n", "0", "-1", " 42 ", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "-9223372036854775809",
            "Glacier", "North Carolina", "Endstone", "1e5", "+7", "-", "+", "héllo", "0x10", "١٢٣", "-９０", "𝟙", "12 "};
        for (String t : texts) {
            StringBuilder e = new StringBuilder();
            for (char c : t.toCharArray()) e.append(String.format("%04x", (int) c));
            java.util.OptionalLong v = WorldOptions.parseSeed(t);
            OUT.println("parse " + (e.length() == 0 ? "-" : e) + " " + (v.isPresent() ? String.valueOf(v.getAsLong()) : "none"));
        }
        RandomSupport.Seed128bit h = RandomSupport.seedFromHashOf("minecraft:offset");
        OUT.println("hashof: " + h.seedLo() + " " + h.seedHi());
        noiseVectors();
        System.exit(0);
    }
}
