package s7;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

import com.destroystokyo.paper.event.player.PlayerClientOptionsChangeEvent;
import com.google.common.io.ByteStreams;
import io.netty.channel.Channel;
import net.kyori.adventure.text.Component;
import net.kyori.adventure.text.format.NamedTextColor;
import org.bukkit.Bukkit;
import org.bukkit.Material;
import org.bukkit.Particle;
import org.bukkit.World;
import org.bukkit.command.Command;
import org.bukkit.command.CommandSender;
import org.bukkit.entity.HumanEntity;
import org.bukkit.entity.Item;
import org.bukkit.entity.Player;
import org.bukkit.event.EventHandler;
import org.bukkit.event.EventPriority;
import org.bukkit.event.Listener;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockDamageAbortEvent;
import org.bukkit.event.block.BlockDamageEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.entity.EntityPickupItemEvent;
import org.bukkit.event.inventory.InventoryClickEvent;
import org.bukkit.event.inventory.InventoryCloseEvent;
import org.bukkit.event.inventory.InventoryDragEvent;
import org.bukkit.event.inventory.InventoryType;
import org.bukkit.event.player.PlayerCommandPreprocessEvent;
import org.bukkit.event.player.PlayerInteractEvent;
import org.bukkit.event.player.PlayerJoinEvent;
import org.bukkit.event.player.PlayerQuitEvent;
import org.bukkit.event.player.PlayerRespawnEvent;
import org.bukkit.event.player.PlayerTeleportEvent;
import org.bukkit.inventory.Inventory;
import org.bukkit.inventory.InventoryHolder;
import org.bukkit.inventory.ItemStack;
import org.bukkit.plugin.java.JavaPlugin;

/**
 * The menus spike S7 clicks in, as servers' plugins build them, and a log line for what else the
 * bot does. The clicks, opens and closes themselves are logged by the harness's plugin.
 */
public final class Menus extends JavaPlugin implements Listener {
    private static final int BUTTON = 35;
    /** How long the server stands still inside every click and close, as a slow server's plugin does. */
    private long delay;
    /** The same inside one click alone: that many clicks from now, 1 for the next one. */
    private int slowIn;
    private long slowBy;
    /** One click that is put back in a menu that lets clicks through: that many from now. */
    private int cancelIn;
    /** Refuse /geyser, as a server does that lets its players use only the commands on its list. */
    private boolean refuses;
    /** The distance it sends to every player; -1: what the client asks for. */
    private int sends = -1;
    /** The hotbar slot a player who leaves is saved with, from 0; -1: the one they have. */
    private int saves = -1;
    /** The other server behind the proxy, which /tpa goes to. */
    private String next = "second";
    /** How many stacks of cobblestone a player who joins has, and nothing else; -1: what they had. */
    private int gives = -1;

    /** One open menu and its kind. */
    private static final class Holder implements InventoryHolder {
        private final String kind;
        private Inventory inventory;
        private int clicks;

        Holder(final String kind) {
            this.kind = kind;
        }

        @Override
        public Inventory getInventory() {
            return this.inventory;
        }
    }

    @Override
    public void onEnable() {
        this.getServer().getPluginManager().registerEvents(this, this);
    }

    private void log(final String what) {
        this.getLogger().info(what + " tick=" + Bukkit.getCurrentTick() + " nanos=" + System.nanoTime());
    }

    // --- The menus -----------------------------------------------------------------------------

    private static ItemStack item(final Material what, final int count, final String name, final String... lore) {
        final ItemStack item = new ItemStack(what, count);
        item.editMeta(meta -> {
            meta.displayName(Component.text(name, NamedTextColor.GREEN));
            final List<Component> lines = new ArrayList<>();
            for (final String line : lore) {
                lines.add(Component.text(line, NamedTextColor.GRAY));
            }
            meta.lore(lines);
        });
        return item;
    }

    private void open(final Player player, final String kind) {
        // Windows that are no chest: what a price step or a sign shop uses.
        switch (kind) {
            case "anvil" -> player.openAnvil(null, true);
            case "crafting" -> player.openWorkbench(null, true);
            case "smithing" -> player.openSmithingTable(null, true);
            case "stonecutter" -> player.openStonecutter(null, true);
            case "hopper", "dispenser", "furnace" -> player.openInventory(
                    Bukkit.createInventory(null, InventoryType.valueOf(kind.toUpperCase(java.util.Locale.ROOT)), Component.text("Menu " + kind)));
            default -> this.chest(player, kind);
        }
    }

    private void chest(final Player player, final String kind) {
        final Holder holder = new Holder(kind);
        final int rows = switch (kind) {
            case "sell4", "sells" -> 4;
            case "closes", "again", "resend", "resendlater" -> 3;
            case "rows1", "rows2", "rows3", "rows4", "rows5" -> kind.charAt(4) - '0';
            default -> 6;
        };
        final String title = switch (kind) {
            case "sell4", "sells" -> "Sell Items";
            case "cancel", "later", "stops", "redraws", "swaps" -> "Quick Sell";
            default -> "Menu " + kind;
        };
        holder.inventory = Bukkit.createInventory(holder, rows * 9, Component.text(title, NamedTextColor.DARK_GRAY));
        final int size = holder.inventory.getSize();
        switch (kind) {
            // The items go into the first three rows; the last one is the menu's own.
            case "sell4", "sells" -> {
                for (int slot = 27; slot < BUTTON; slot++) {
                    holder.inventory.setItem(slot, item(Material.GRAY_STAINED_GLASS_PANE, 1, " "));
                }
                holder.inventory.setItem(BUTTON, item(Material.LIME_DYE, 1, "Confirm", "Click to sell", "everything above"));
            }
            // Every slot another count, so that a slot taken for another shows.
            case "six" -> {
                for (int slot = 0; slot < size; slot++) {
                    holder.inventory.setItem(slot, item(slot % 2 == 0 ? Material.PAPER : Material.STONE, slot + 1, "Slot " + slot, "Lore " + slot));
                }
            }
            // Five rows for the items, and buttons below.
            case "cancel", "later", "stops", "redraws", "swaps" -> holder.inventory.setItem(49, item(Material.LIME_DYE, 1, "Confirm"));
            default -> {
                for (int slot = 0; slot < size; slot += 2) {
                    holder.inventory.setItem(slot, item(Material.PAPER, slot + 1, "Slot " + slot));
                }
            }
        }
        player.openInventory(holder.inventory);
        if (kind.equals("closes")) {
            Bukkit.getScheduler().runTaskLater(this, () -> player.closeInventory(), 20);
        }
    }

    @EventHandler
    public void onClick(final InventoryClickEvent event) {
        if (!(event.getView().getTopInventory().getHolder() instanceof Holder holder)) {
            return;
        }
        this.standStill(this.slowIn > 0 && --this.slowIn == 0 ? this.slowBy : this.delay);
        holder.clicks++;
        if (this.cancelIn > 0 && --this.cancelIn == 0) {
            event.setCancelled(true);
            this.log("s7-put-back player=" + event.getWhoClicked().getName() + " slot=" + event.getRawSlot());
            return;
        }
        final int raw = event.getRawSlot();
        switch (holder.kind) {
            case "sell4", "sells" -> {
                if (raw >= 27 && raw < 36) {
                    event.setCancelled(true);
                    if (raw == BUTTON) {
                        this.sell(event.getWhoClicked(), holder.inventory, 27);
                        if (holder.kind.equals("sells")) {
                            Bukkit.getScheduler().runTask(this, () -> event.getWhoClicked().closeInventory());
                        }
                    }
                }
            }
            case "cancel" -> {
                event.setCancelled(true);
                this.moves(event.getWhoClicked(), holder.inventory, event.getClickedInventory(), event.getSlot(), raw);
            }
            // The same, and the whole inventory sent again each time, as many plugins do.
            case "redraws" -> {
                event.setCancelled(true);
                this.moves(event.getWhoClicked(), holder.inventory, event.getClickedInventory(), event.getSlot(), raw);
                ((Player) event.getWhoClicked()).updateInventory();
            }
            // It cancels no more after 20 clicks: then the player's own clicks do what they do in a chest.
            case "stops" -> {
                if (holder.clicks <= 20) {
                    event.setCancelled(true);
                    this.moves(event.getWhoClicked(), holder.inventory, event.getClickedInventory(), event.getSlot(), raw);
                }
            }
            // After 20 clicks another menu stands in its place, which lets the player's clicks through.
            case "swaps" -> {
                event.setCancelled(true);
                this.moves(event.getWhoClicked(), holder.inventory, event.getClickedInventory(), event.getSlot(), raw);
                if (holder.clicks == 20) {
                    Bukkit.getScheduler().runTask(this, () -> this.open((Player) event.getWhoClicked(), "after"));
                }
            }
            case "after" -> this.log("s7-late player=" + event.getWhoClicked().getName() + " slot=" + raw + " action=" + event.getAction());
            // Its own slots are buttons, and each click on one sends the whole inventory again, at
            // once or a tick later. The player's slots are free.
            case "resend", "resendlater" -> {
                if (raw < 27) {
                    event.setCancelled(true);
                    final Player player = (Player) event.getWhoClicked();
                    if (holder.kind.equals("resend")) {
                        player.updateInventory();
                    } else {
                        Bukkit.getScheduler().runTask(this, player::updateInventory);
                    }
                }
            }
            // The same a tick later, as a plugin does that opens or changes menus only then.
            case "later" -> {
                event.setCancelled(true);
                final Inventory clicked = event.getClickedInventory();
                final int slot = event.getSlot();
                Bukkit.getScheduler().runTask(this, () -> this.moves(event.getWhoClicked(), holder.inventory, clicked, slot, raw));
            }
            // A click leads to a second menu: put straight in the first one's place, a tick later behind a close, or both at once.
            case "asks", "askslater", "askscloses" -> {
                event.setCancelled(true);
                if (event.getWhoClicked() instanceof Player player) {
                    final Runnable next = () -> {
                        if (!holder.kind.equals("asks")) {
                            player.closeInventory();
                        }
                        this.open(player, "six");
                    };
                    if (holder.kind.equals("askslater")) {
                        Bukkit.getScheduler().runTask(this, next);
                    } else {
                        next.run();
                    }
                }
            }
            case "again" -> {
                event.setCancelled(true);
                if (event.getWhoClicked() instanceof Player player) {
                    Bukkit.getScheduler().runTask(this, () -> this.open(player, "again"));
                }
            }
            default -> event.setCancelled(true);
        }
    }

    @EventHandler
    public void onJoin(final PlayerJoinEvent event) {
        final Player player = event.getPlayer();
        if (this.gives >= 0) {
            player.getInventory().clear();
            for (int slot = 0; slot < this.gives; slot++) {
                player.getInventory().setItem(slot, new ItemStack(Material.COBBLESTONE, 64));
            }
        }
        this.log("s7-join player=" + player.getName() + " own=" + count(player.getInventory(), Material.COBBLESTONE));
        if (this.sends >= 0) {
            event.getPlayer().setSendViewDistance(this.sends);
        }
    }

    /** Before the server saves them: the slot it gives them at their next join (P18.37). */
    @EventHandler
    public void onQuit(final PlayerQuitEvent event) {
        if (this.saves >= 0) {
            event.getPlayer().getInventory().setHeldItemSlot(this.saves);
        }
        this.log("s7-quit player=" + event.getPlayer().getName() + " own=" + count(event.getPlayer().getInventory(), Material.COBBLESTONE));
    }

    /** The plugin's question as the server gets it: the distance in the client's settings. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onSettings(final PlayerClientOptionsChangeEvent event) {
        this.log("s7-asked player=" + event.getPlayer().getName() + " distance=" + event.getViewDistance());
    }

    @EventHandler
    public void onClose(final InventoryCloseEvent event) {
        if (event.getView().getTopInventory().getHolder() instanceof Holder holder) {
            this.log("s7-closed player=" + event.getPlayer().getName() + " kind=" + holder.kind + " why=" + event.getReason()
                    + " left=" + count(holder.inventory, Material.COBBLESTONE));
            this.standStill(this.delay);
        }
    }

    /**
     * Writes a plugin message for the proxy onto the player's connection. Paper's own way
     * (sendPluginMessage) keeps one from another thread until the server's own thread runs again.
     */
    private void writes(final Player player, final byte[] message) {
        try {
            final Object id = Class.forName("net.minecraft.resources.Identifier").getMethod("parse", String.class).invoke(null, "bungeecord:main");
            final Object payload = Class.forName("net.minecraft.network.protocol.common.custom.DiscardedPayload")
                    .getConstructors()[0].newInstance(id, message);
            final Object packet = Class.forName("net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket")
                    .getConstructor(Class.forName("net.minecraft.network.protocol.common.custom.CustomPacketPayload")).newInstance(payload);
            final Object handle = player.getClass().getMethod("getHandle").invoke(player);
            final Object listener = handle.getClass().getField("connection").get(handle);
            final Object connection = listener.getClass().getField("connection").get(listener);
            ((Channel) connection.getClass().getField("channel").get(connection)).writeAndFlush(packet);
        } catch (final ReflectiveOperationException unknown) {
            this.getLogger().warning("s7-connect " + unknown);
        }
    }

    /** The proxy moves the player to that server, that many milliseconds from now. */
    private void connect(final Player player, final String server, final long in) {
        final var message = ByteStreams.newDataOutput();
        message.writeUTF("Connect");
        message.writeUTF(server);
        Thread.startVirtualThread(() -> {
            this.standStill(in);
            this.writes(player, message.toByteArray());
        });
    }

    private void standStill(final long millis) {
        try {
            Thread.sleep(millis);
        } catch (final InterruptedException interrupted) {
            Thread.currentThread().interrupt();
        }
    }

    /** Moves the clicked stack over by itself, whatever kind of click it was: in, or back out. */
    private void moves(final HumanEntity player, final Inventory menu, final Inventory clicked, final int slot, final int raw) {
        if (raw == 49) {
            this.sell(player, menu, 45);
            return;
        }
        final ItemStack stack = clicked == null ? null : clicked.getItem(slot);
        if (stack == null || stack.isEmpty()) {
            this.log("s7-nothing player=" + player.getName() + " raw=" + raw);
            return;
        }
        final Inventory other = clicked == menu ? player.getInventory() : menu;
        for (int to = 0; to < (other == menu ? 45 : 36); to++) {
            final ItemStack there = other.getItem(to);
            if (there == null || there.isEmpty()) {
                other.setItem(to, stack.clone());
                clicked.setItem(slot, null);
                this.log("s7-moved player=" + player.getName() + " raw=" + raw + (clicked == menu ? " out" : " in") + " to=" + to + " count=" + stack.getAmount());
                return;
            }
        }
    }

    private void sell(final HumanEntity player, final Inventory menu, final int slots) {
        int sold = 0;
        for (int slot = 0; slot < slots; slot++) {
            final ItemStack stack = menu.getItem(slot);
            if (stack != null) {
                sold += stack.getAmount();
                menu.setItem(slot, null);
            }
        }
        this.log("s7-sold player=" + player.getName() + " count=" + sold);
    }

    @EventHandler
    public void onDrag(final InventoryDragEvent event) {
        if (event.getView().getTopInventory().getHolder() instanceof Holder) {
            event.setCancelled(true);
        }
    }

    @EventHandler
    public void onCommand(final PlayerCommandPreprocessEvent event) {
        if (this.refuses && event.getMessage().startsWith("/geyser")) {
            event.setCancelled(true);
            event.getPlayer().sendMessage("Unknown command.");
        }
    }

    // --- What else the bot does ----------------------------------------------------------------

    @EventHandler(priority = EventPriority.MONITOR)
    public void onDamage(final BlockDamageEvent event) {
        this.log("s7-dig player=" + event.getPlayer().getName() + " block=" + event.getBlock().getType());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onAbort(final BlockDamageAbortEvent event) {
        this.log("s7-dig-abort player=" + event.getPlayer().getName() + " block=" + event.getBlock().getType());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onBreak(final BlockBreakEvent event) {
        this.log("s7-break player=" + event.getPlayer().getName() + " block=" + event.getBlock().getType() + " cancelled=" + event.isCancelled()
                + " tool=" + event.getPlayer().getInventory().getItemInMainHand().getType());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onPlace(final BlockPlaceEvent event) {
        this.log("s7-place player=" + event.getPlayer().getName() + " block=" + event.getBlock().getType() + " cancelled=" + event.isCancelled());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onPickup(final EntityPickupItemEvent event) {
        final Item item = event.getItem();
        this.log("s7-pickup player=" + event.getEntity().getName() + " item=" + item.getItemStack().getType() + " count=" + item.getItemStack().getAmount());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onInteract(final PlayerInteractEvent event) {
        this.log("s7-interact player=" + event.getPlayer().getName() + " action=" + event.getAction() + " item=" + event.getMaterial()
                + " hand=" + event.getHand());
    }

    /** The server puts a player who moved wrongly back with a teleport of its own. */
    @EventHandler(priority = EventPriority.MONITOR)
    public void onTeleport(final PlayerTeleportEvent event) {
        this.log("s7-teleport player=" + event.getPlayer().getName() + " cause=" + event.getCause());
    }

    @EventHandler(priority = EventPriority.MONITOR)
    public void onRespawn(final PlayerRespawnEvent event) {
        this.log("s7-respawn player=" + event.getPlayer().getName());
    }

    // --- The controls --------------------------------------------------------------------------

    private static int count(final Inventory inventory, final Material what) {
        int count = 0;
        for (final ItemStack stack : inventory.getStorageContents()) {
            count += stack != null && stack.getType() == what ? stack.getAmount() : 0;
        }
        return count;
    }

    @Override
    public boolean onCommand(final CommandSender sender, final Command command, final String label, final String[] args) {
        if (command.getName().equals("menu")) {
            if (sender instanceof Player player && args.length == 1) {
                this.open(player, args[0]);
            }
            return true;
        }
        // A command that uses what's in the hand, as /ah sell does, but says it and takes nothing.
        if (command.getName().equals("hand")) {
            if (sender instanceof Player player && args.length == 1) {
                final var own = player.getInventory();
                this.log("s7-ran player=" + player.getName() + " id=" + args[0] + " slot=" + own.getHeldItemSlot()
                        + " item=" + own.getItemInMainHand().getType().getKey().getKey());
            }
            return true;
        }
        // To the other server, as a network's own /tpa does it: after so many milliseconds. A second number
        // has the server stand still that long in the player's next click, so that the move meets it on its way.
        if (command.getName().equals("tpa")) {
            if (sender instanceof Player player && args.length > 0) {
                if (args.length > 1) {
                    this.slowIn = 1;
                    this.slowBy = Long.parseLong(args[1]);
                }
                this.log("s7-tpa player=" + player.getName() + " to=" + this.next);
                this.connect(player, this.next, Long.parseLong(args[0]));
            }
            return true;
        }
        if (sender instanceof Player || args.length == 0) {
            return true;
        }
        final Player player = args.length > 1 ? Bukkit.getPlayerExact(args[1]) : null;
        switch (args[0]) {
            // 36 full stacks of one item.
            case "stock" -> {
                final Material what = Material.valueOf(args[2]);
                for (int slot = 0; player != null && slot < 36; slot++) {
                    player.getInventory().setItem(slot, new ItemStack(what, what.getMaxStackSize()));
                }
            }
            // Where a player's items are: their own slots, the open menu, the cursor and the ground.
            case "count" -> {
                final Material what = Material.valueOf(args[2]);
                int ground = 0;
                for (final Item item : Bukkit.getWorlds().getFirst().getEntitiesByClass(Item.class)) {
                    ground += item.getItemStack().getType() == what ? item.getItemStack().getAmount() : 0;
                }
                if (player != null) {
                    final ItemStack cursor = player.getItemOnCursor();
                    final Inventory top = player.getOpenInventory().getTopInventory();
                    sender.sendMessage("own=" + count(player.getInventory(), what) + " menu=" + (top.getHolder() instanceof Holder ? count(top, what) : 0)
                            + " cursor=" + (cursor.getType() == what ? cursor.getAmount() : 0) + " ground=" + ground);
                }
            }
            // Every stack the server has, by the slot number the player's open screen gives it.
            case "slots" -> {
                if (player != null) {
                    final var view = player.getOpenInventory();
                    final int size = view.getTopInventory().getHolder() instanceof Holder holder ? holder.inventory.getSize() + 36 : 0;
                    final StringBuilder out = new StringBuilder("slots=" + size);
                    for (int slot = 0; slot < size; slot++) {
                        final ItemStack stack = view.getItem(slot);
                        if (stack != null && !stack.isEmpty()) {
                            out.append(' ').append(slot).append(':').append(stack.getType().getKey().getKey()).append('*').append(stack.getAmount());
                        }
                    }
                    sender.sendMessage(out.toString());
                }
            }
            case "blocks" -> {
                // Each `setblock x y z state` of a file, without a neighbour's update (world.sh).
                final World world = Bukkit.getWorlds().getFirst();
                int placed = 0;
                try {
                    for (final String line : Files.readAllLines(Path.of(args[1]))) {
                        final String[] parts = line.split(" ");
                        world.getBlockAt(Integer.parseInt(parts[1]), Integer.parseInt(parts[2]), Integer.parseInt(parts[3]))
                                .setBlockData(Bukkit.createBlockData("minecraft:" + parts[4]), false);
                        placed++;
                    }
                } catch (final java.io.IOException unread) {
                    sender.sendMessage(unread.toString());
                }
                sender.sendMessage("placed " + placed);
            }
            // One item in each hotbar slot, the ones named, in their order.
            case "hotbar" -> {
                for (int slot = 0; player != null && slot < 9; slot++) {
                    player.getInventory().setItem(slot, new ItemStack(Material.valueOf(args[2 + slot])));
                }
            }
            case "saves" -> this.saves = Integer.parseInt(args[1]);
            // The proxy moves the player, that many milliseconds from now: the message a hub's plugin
            // sends, which Velocity and BungeeCord both take. It goes out while the server stands still.
            case "connect" -> this.connect(player, args[2], Long.parseLong(args[3]));
            case "next" -> this.next = args[1];
            case "gives" -> this.gives = Integer.parseInt(args[1]);
            // Sounds and particles at the player, so many of each a tick for so many ticks: what a farm's server sends.
            case "noise" -> {
                final int each = Integer.parseInt(args[2]);
                final long until = Bukkit.getCurrentTick() + Long.parseLong(args[3]);
                Bukkit.getScheduler().runTaskTimer(this, task -> {
                    for (int i = 0; player != null && i < each; i++) {
                        player.playSound(player.getLocation(), "minecraft:block.bell.use", 1, 1);
                        player.spawnParticle(Particle.FLAME, player.getLocation(), 1);
                    }
                    if (player == null || !player.isOnline() || Bukkit.getCurrentTick() >= until) {
                        task.cancel();
                    }
                }, 1, 1);
            }
            case "refuse" -> this.refuses = args[1].equals("on");
            case "delay" -> this.delay = Long.parseLong(args[1]);
            // The next tick takes that long, whatever the player does.
            case "stall" -> Bukkit.getScheduler().runTask(this, () -> this.standStill(Long.parseLong(args[1])));
            // How far the server lets a player see, and with a second number a distance it sends to
            // everyone on it and to who comes later, whatever a client asks for. A distance set for
            // the world wouldn't do that: Paper goes by the client's all the same.
            case "distance" -> {
                Bukkit.getWorlds().getFirst().setViewDistance(Integer.parseInt(args[1]));
                this.sends = args.length > 2 ? Integer.parseInt(args[2]) : -1;
                Bukkit.getOnlinePlayers().forEach(each -> each.setSendViewDistance(this.sends));
            }
            case "slow" -> {
                this.slowIn = Integer.parseInt(args[1]);
                this.slowBy = Long.parseLong(args[2]);
            }
            case "cancel" -> this.cancelIn = Integer.parseInt(args[1]);
            default -> sender.sendMessage("?");
        }
        return true;
    }
}
