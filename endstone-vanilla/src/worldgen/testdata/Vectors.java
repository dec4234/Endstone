// Prints the reference values in vectors_26.3.txt from the vanilla 26.3 classes.
// Compile and run it with the 26.3 client jar and its libraries on the class path:
//   javac -encoding UTF-8 -cp <classpath> Vectors.java && java -cp <classpath>;. Vectors > vectors_26.3.txt
import net.minecraft.util.Mth;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.biome.BiomeManager;
import net.minecraft.world.level.levelgen.*;

public class Vectors {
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
        System.out.println(s);
    }

    public static void main(String[] a) {
        long[] seeds = {0L, 1L, -1L, 12345L, -4172144997902289642L, Long.MIN_VALUE, Long.MAX_VALUE};
        for (long seed : seeds) {
            dump("legacy " + seed, new LegacyRandomSource(seed));
            dump("xoro " + seed, new XoroshiroRandomSource(seed));
            RandomSupport.Seed128bit u = RandomSupport.upgradeSeedTo128bit(seed);
            System.out.println("upgrade " + seed + ": " + u.seedLo() + " " + u.seedHi());
            System.out.println("stafford " + seed + ": " + RandomSupport.mixStafford13(seed));
            System.out.println("obfuscate " + seed + ": " + BiomeManager.obfuscateSeed(seed));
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
            System.out.println("worldgen " + seed + ": " + deco + " " + feat + " " + decoL + " " + featL + " " + large + " " + salt + " " + count + " " + slime + " " + Double.doubleToRawLongBits(wgauss));
            for (String h : new String[]{"minecraft:temperature", "minecraft:aquifer", "minecraft:ore"}) {
                PositionalRandomFactory root = WorldgenRandom.Algorithm.XOROSHIRO.newInstance(seed).forkPositional();
                System.out.println("state " + seed + " " + h + ": " + root.fromHashOf(h).forkPositional().at(1, 2, 3).nextLong());
            }
            System.out.println("noise " + seed + ": " + WorldgenRandom.Algorithm.XOROSHIRO.newInstance(seed).forkPositional().fromHashOf("minecraft:temperature").nextLong()
                + " " + WorldgenRandom.Algorithm.LEGACY.newInstance(seed).forkPositional().fromHashOf("minecraft:temperature").nextLong());
        }
        System.out.println("getseed: " + Mth.getSeed(0, 0, 0) + " " + Mth.getSeed(12, -64, -300) + " " + Mth.getSeed(-30000000, 320, 30000000));
        String[] texts = {"", "   ", "\t\n", "0", "-1", " 42 ", "9223372036854775807", "9223372036854775808", "-9223372036854775808", "-9223372036854775809",
            "Glacier", "North Carolina", "Endstone", "1e5", "+7", "-", "+", "héllo", "0x10", "١٢٣", "-９０", "𝟙", "12 "};
        for (String t : texts) {
            StringBuilder e = new StringBuilder();
            for (char c : t.toCharArray()) e.append(String.format("%04x", (int) c));
            java.util.OptionalLong v = WorldOptions.parseSeed(t);
            System.out.println("parse " + (e.length() == 0 ? "-" : e) + " " + (v.isPresent() ? String.valueOf(v.getAsLong()) : "none"));
        }
        RandomSupport.Seed128bit h = RandomSupport.seedFromHashOf("minecraft:offset");
        System.out.println("hashof: " + h.seedLo() + " " + h.seedHi());
    }
}
