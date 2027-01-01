package afkfleet.harness;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeSet;

import net.kyori.adventure.text.Component;
import org.bukkit.Chunk;
import org.bukkit.ChunkSnapshot;
import org.bukkit.Location;
import org.bukkit.Material;
import org.bukkit.Registry;
import org.bukkit.World;
import org.bukkit.block.BlockType;
import org.bukkit.block.TileState;
import org.bukkit.block.data.Ageable;
import org.bukkit.block.data.BlockData;
import org.bukkit.entity.ArmorStand;
import org.bukkit.entity.Chicken;
import org.bukkit.entity.Player;
import org.bukkit.plugin.Plugin;
import org.bukkit.scheduler.BukkitTask;

/**
 * What the live view's slow tests look into (Plan.md P18.9, ADR-0080): a rock full of ores with
 * closed rooms, the server's own word about the true blocks, and what Paper calls solid.
 *
 * <p>A rock is built before a bot comes near, so its chunks go out as any other's: with fakes, if
 * the server has anti-xray on. What answers more than an RCON packet holds goes into a file in the
 * server's folder.
 */
final class Rock {
    /** How far a rock reaches from the bot's place to each side, down and up. */
    private static final int SIDE = 22;
    private static final int DOWN = 20;
    private static final int UP = 10;

    private static final Material[] ORES = {
        Material.DIAMOND_ORE, Material.IRON_ORE, Material.GOLD_ORE, Material.EMERALD_ORE, Material.LAPIS_ORE,
    };
    private static final Material[] ORES_OF_THE_NETHER = {
        Material.NETHER_GOLD_ORE, Material.NETHER_QUARTZ_ORE, Material.ANCIENT_DEBRIS,
    };

    private final Random random = new Random(18_009);
    private final World world;
    private final int x;
    private final int y;
    private final int z;

    private Rock(World world, int x, int y, int z) {
        this.world = world;
        this.x = x;
        this.y = y;
        this.z = z;
    }

    /**
     * A rock around a room in which a bot stands at {@code x}, {@code y}, {@code z}, and around it
     * four others: one in the east behind three blocks of rock, with a chest and somebody in it,
     * one in the south behind a closed door, one in the west behind three blocks, and one below,
     * under a shaft that the block under the bot closes. Three, because Paper fakes no block that
     * truly has air beside it: in a thinner wall there'd be nothing to uncover.
     */
    static void build(World world, int x, int y, int z) {
        Rock rock = new Rock(world, x, y, z);
        rock.fill(-SIDE, -DOWN, -SIDE, SIDE, UP, SIDE);
        rock.room(-1, 0, -1, 1, 2, 1);
        rock.room(5, 0, -3, 11, 4, 3);
        rock.room(-1, 0, 3, 1, 2, 8);
        rock.room(-11, 0, -2, -5, 3, 2);
        rock.room(-4, -14, -4, 4, -6, 4);
        rock.room(0, -5, 0, 0, -2, 0);
        rock.set(0, -1, 0, Material.SMOOTH_STONE);
        rock.set(0, -6, 0, Material.AIR);
        for (int dx = -4; dx <= 4; dx++) {
            for (int dz = -4; dz <= 4; dz++) {
                rock.set(dx, -15, dz, Material.HAY_BLOCK);
            }
        }
        rock.set(8, 0, 0, Material.CHEST);
        world.getBlockAt(x, y, z + 2).setBlockData(
                Material.OAK_DOOR.createBlockData("[half=lower,facing=south]"), false);
        world.getBlockAt(x, y + 1, z + 2).setBlockData(
                Material.OAK_DOOR.createBlockData("[half=upper,facing=south]"), false);
        rock.stand(6, 0, 1, "Deep", true);
        rock.stand(1, 0, 1, "Seen", true);
        rock.stand(1, 0, -1, "Unseen", false);
    }

    private void set(int dx, int dy, int dz, Material material) {
        world.getBlockAt(x + dx, y + dy, z + dz).setType(material, false);
    }

    private Material rock() {
        return world.getEnvironment() == World.Environment.NETHER ? Material.NETHERRACK : Material.STONE;
    }

    private Material ore() {
        Material[] ores = world.getEnvironment() == World.Environment.NETHER ? ORES_OF_THE_NETHER : ORES;
        return ores[random.nextInt(ores.length)];
    }

    /** Rock with an ore in every eighth place, and a hole of one block in every fiftieth. */
    private void fill(int ax, int ay, int az, int bx, int by, int bz) {
        for (int dx = ax; dx <= bx; dx++) {
            for (int dy = ay; dy <= by; dy++) {
                for (int dz = az; dz <= bz; dz++) {
                    int drawn = random.nextInt(200);
                    set(dx, dy, dz, drawn < 25 ? ore() : drawn < 29 ? Material.AIR : rock());
                }
            }
        }
    }

    /** Air, and around it a wall without holes, so that nothing leads out of it. */
    private void room(int ax, int ay, int az, int bx, int by, int bz) {
        for (int dx = ax - 1; dx <= bx + 1; dx++) {
            for (int dy = ay - 1; dy <= by + 1; dy++) {
                for (int dz = az - 1; dz <= bz + 1; dz++) {
                    boolean isInside = dx >= ax && dx <= bx && dy >= ay && dy <= by && dz >= az && dz <= bz;
                    set(dx, dy, dz, isInside ? Material.AIR : random.nextInt(4) == 0 ? ore() : rock());
                }
            }
        }
    }

    private void stand(int dx, int dy, int dz, String name, boolean isVisible) {
        world.spawn(new Location(world, x + dx + 0.5, y + dy, z + dz + 0.5), ArmorStand.class, stand -> {
            stand.customName(Component.text(name));
            stand.setCustomNameVisible(true);
            stand.setVisible(isVisible);
            stand.setGravity(false);
        });
    }

    /** A hall in which {@code chickens} walk about and 150 blocks of wheat change in every tick. */
    static BukkitTask farm(Plugin plugin, World world, int x, int y, int z, int chickens) {
        Random random = new Random(18_009);
        for (int dx = -13; dx <= 13; dx++) {
            for (int dy = -1; dy <= 5; dy++) {
                for (int dz = -13; dz <= 13; dz++) {
                    boolean isInside = Math.abs(dx) < 13 && Math.abs(dz) < 13 && dy >= 0 && dy < 5;
                    world.getBlockAt(x + dx, y + dy, z + dz)
                            .setType(isInside ? Material.AIR : Material.STONE, false);
                }
            }
        }
        for (int chicken = 0; chicken < chickens; chicken++) {
            world.spawn(new Location(world, x + random.nextInt(-10, 11), y, z + random.nextInt(-10, 11)),
                    Chicken.class);
        }
        return plugin.getServer().getScheduler().runTaskTimer(plugin, () -> {
            for (int change = 0; change < 150; change++) {
                Ageable wheat = (Ageable) Material.WHEAT.createBlockData();
                wheat.setAge(random.nextInt(wheat.getMaximumAge() + 1));
                int dx = random.nextInt(-12, 13);
                int dz = random.nextInt(-12, 13);
                if (Math.abs(dx) > 1 || Math.abs(dz) > 1) {
                    world.getBlockAt(x + dx, y + 3, z + dz).setBlockData(wheat, false);
                }
            }
        }, 1, 1);
    }

    /**
     * Writes the true blocks of every loaded chunk up to {@code chunks} from {@code player}'s into
     * {@code truth.txt}: the states' names, one a line, an empty line, and a line for each section
     * of the world with its place and how often which state follows, x first, then z, then y.
     */
    static String truth(Player player, int chunks) {
        World world = player.getWorld();
        Map<BlockData, Integer> numbers = new HashMap<>();
        List<String> names = new ArrayList<>();
        StringBuilder sections = new StringBuilder();
        Chunk here = player.getLocation().getChunk();
        int written = 0;
        for (int cx = here.getX() - chunks; cx <= here.getX() + chunks; cx++) {
            for (int cz = here.getZ() - chunks; cz <= here.getZ() + chunks; cz++) {
                if (!world.isChunkLoaded(cx, cz)) {
                    continue;
                }
                written++;
                ChunkSnapshot chunk = world.getChunkAt(cx, cz).getChunkSnapshot(false, false, false);
                for (int cy = world.getMinHeight() >> 4; cy < world.getMaxHeight() >> 4; cy++) {
                    sections.append(cx).append(' ').append(cy).append(' ').append(cz);
                    int last = -1;
                    int times = 0;
                    for (int cell = 0; cell < 4096; cell++) {
                        BlockData block = chunk.getBlockData(cell & 15, (cy << 4) + (cell >> 8), cell >> 4 & 15);
                        int number = numbers.computeIfAbsent(block, added -> {
                            names.add(added.getAsString());
                            return names.size() - 1;
                        });
                        if (number != last && times > 0) {
                            sections.append(' ').append(last).append(':').append(times);
                            times = 0;
                        }
                        last = number;
                        times++;
                    }
                    sections.append(' ').append(last).append(':').append(times).append('\n');
                }
            }
        }
        write("truth.txt", String.join("\n", names) + "\n\n" + sections);
        return "truth " + written;
    }

    /**
     * Writes into {@code states.txt} what fleet-mc's lists are held against: how many states there
     * are, which of them {@code solid} is true for, and the blocks that have a block entity.
     */
    static String states(String version, boolean[] solid) {
        StringBuilder out = new StringBuilder("version " + version + "\nstates " + solid.length + "\nsolid");
        for (int first = 0; first < solid.length; first++) {
            if (solid[first]) {
                int last = first;
                while (last + 1 < solid.length && solid[last + 1]) {
                    last++;
                }
                out.append(' ').append(first).append('-').append(last);
                first = last;
            }
        }
        Collection<String> withEntity = new TreeSet<>();
        for (BlockType block : Registry.BLOCK) {
            if (block.createBlockData().createBlockState() instanceof TileState) {
                withEntity.add(block.getKey().getKey());
            }
        }
        write("states.txt", out.append("\nblock-entities ").append(String.join(" ", withEntity)).append('\n').toString());
        return "states " + solid.length;
    }

    private static void write(String file, String text) {
        try {
            Files.writeString(Path.of(file), text);
        } catch (IOException unwritten) {
            throw new UncheckedIOException(unwritten);
        }
    }
}
