package gravel;

import java.util.Arrays;
import java.util.List;
import java.util.stream.Collectors;
import org.bukkit.Instrument;
import org.bukkit.Note;
import org.bukkit.block.Block;
import org.bukkit.block.BlockState;
import org.bukkit.entity.Entity;
import org.bukkit.entity.Player;
import org.bukkit.event.block.BlockBreakEvent;
import org.bukkit.event.block.BlockBurnEvent;
import org.bukkit.event.block.BlockCanBuildEvent;
import org.bukkit.event.block.BlockDamageEvent;
import org.bukkit.event.block.BlockDispenseEvent;
import org.bukkit.event.block.BlockExpEvent;
import org.bukkit.event.block.BlockExplodeEvent;
import org.bukkit.event.block.BlockFadeEvent;
import org.bukkit.event.block.BlockFormEvent;
import org.bukkit.event.block.BlockFromToEvent;
import org.bukkit.event.block.BlockGrowEvent;
import org.bukkit.event.block.BlockIgniteEvent;
import org.bukkit.event.block.BlockMultiPlaceEvent;
import org.bukkit.event.block.BlockPhysicsEvent;
import org.bukkit.event.block.BlockPistonEvent;
import org.bukkit.event.block.BlockPistonExtendEvent;
import org.bukkit.event.block.BlockPistonRetractEvent;
import org.bukkit.event.block.BlockPlaceEvent;
import org.bukkit.event.block.BlockRedstoneEvent;
import org.bukkit.event.block.BlockSpreadEvent;
import org.bukkit.event.block.EntityBlockFormEvent;
import org.bukkit.event.block.LeavesDecayEvent;
import org.bukkit.event.block.NotePlayEvent;
import org.bukkit.event.block.SignChangeEvent;
import org.bukkit.inventory.ItemStack;

final class BlockEvents {
    private BlockEvents() {
    }

    static void register() {
        Events.raw("break", BlockEvents::broken, BlockBreakEvent.class);
        Events.add("damage", BlockDamageEvent.class, args -> new BlockDamageEvent(args.person(0), args.block(1), args.item(2), args.flag(3)),
            event -> Events.unless(event, event.getInstaBreak() ? 2 : null));
        Events.raw("place", BlockEvents::place, BlockPlaceEvent.class);
        Events.add("can_build", BlockCanBuildEvent.class, args -> new BlockCanBuildEvent(args.block(0), args.number(1), args.flag(2)),
            BlockCanBuildEvent::isBuildable);
        Events.add("sign", SignChangeEvent.class, args -> new SignChangeEvent(args.block(1), args.person(0),
            args.<String>list(2).toArray(new String[4])), BlockEvents::sign);

        Events.add("burn", BlockBurnEvent.class, args -> new BlockBurnEvent(args.block(0)));
        Events.add("decay", LeavesDecayEvent.class, args -> new LeavesDecayEvent(args.block(0)));
        Events.add("fade", BlockFadeEvent.class, args -> new BlockFadeEvent(args.block(0), Events.future(args.block(0), args.number(1))));
        Events.raw("form", BlockEvents::form, BlockFormEvent.class);
        Events.add("spread", BlockSpreadEvent.class,
            args -> new BlockSpreadEvent(args.block(0), args.block(1), Events.future(args.block(0), args.number(2))));
        Events.add("grow", BlockGrowEvent.class, args -> new BlockGrowEvent(args.block(0), Events.future(args.block(0), args.number(1))));
        Events.add("flow", BlockFromToEvent.class, args -> new BlockFromToEvent(args.block(0), args.block(1)));
        Events.add("ignite", BlockIgniteEvent.class, args -> new BlockIgniteEvent(args.block(0),
            BlockIgniteEvent.IgniteCause.valueOf(args.text(1)), args.entity(2), args.block(3)));
        Events.add("physics", BlockPhysicsEvent.class, args -> new BlockPhysicsEvent(args.block(0), args.number(1)));
        Events.raw("piston", BlockEvents::piston, BlockPistonExtendEvent.class, BlockPistonRetractEvent.class);
        Events.add("redstone", BlockRedstoneEvent.class, args -> new BlockRedstoneEvent(args.block(0), args.number(1), args.number(2)),
            BlockRedstoneEvent::getNewCurrent);
        Events.add("note", NotePlayEvent.class,
            args -> new NotePlayEvent(args.block(0), Instrument.getByType((byte) args.number(1)), new Note(args.number(2))),
            event -> Events.unless(event, new int[] {event.getInstrument().getType(), event.getNote().getId()}));
        Events.add("dispense", BlockDispenseEvent.class,
            args -> new BlockDispenseEvent(args.block(0), args.item(1), Events.vector(args.list(2))),
            event -> Events.unless(event, Events.reply("item", Items.write(event.getItem()), "motion", Events.write(event.getVelocity()))));
        Events.add("block_experience", BlockExpEvent.class, args -> new BlockExpEvent(args.block(0), args.number(1)), BlockExpEvent::getExpToDrop);
        Events.add("block_explode", BlockExplodeEvent.class,
            args -> new BlockExplodeEvent(args.block(0), Events.blocks((int[]) args.get(1)), (float) args.decimal(2)),
            event -> Events.unless(event, Events.reply("blocks", Events.write(event.blockList()), "yield", event.getYield())));
    }

    private static Object broken(Args args) {
        BlockBreakEvent event = new BlockBreakEvent(args.block(1), args.person(0));
        event.setExpToDrop(args.number(2));
        event.setCancelled(args.flag(3));
        Events.fire(event);

        return event.isCancelled() ? -1 : event.getExpToDrop();
    }

    private static Object place(Args args) {
        Block block = args.block(1);
        Player person = args.person(0);
        ItemStack held = person.getItemInHand();
        List<Object> replaced = args.list(2);
        List<BlockState> states = replaced.stream().map(BlockEvents::before).collect(Collectors.toList());
        BlockPlaceEvent event = states.size() > 1 ? new BlockMultiPlaceEvent(states, args.block(3), held, person, args.flag(4))
            : new BlockPlaceEvent(block, states.get(0), args.block(3), held, person, args.flag(4));
        Events.fire(event);

        return event.isCancelled() || !event.canBuild() ? true : null;
    }

    private static BlockState before(Object saved) {
        int[] spot = (int[]) saved;

        return Events.future(Realm.blockFrom(spot), spot[4]);
    }

    private static Object sign(SignChangeEvent event) {
        List<String> lines = Arrays.stream(event.getLines()).map(line -> line == null ? "" : line).collect(Collectors.toList());

        return Events.unless(event, lines);
    }

    private static Object form(Args args) {
        Entity maker = args.entity(2);
        Block block = args.block(0);
        BlockState made = Events.future(block, args.number(1));
        BlockFormEvent event = maker == null ? new BlockFormEvent(block, made) : new EntityBlockFormEvent(maker, block, made);

        return Events.cancelled(Events.fire(event));
    }

    private static Object piston(Args args) {
        Block block = args.block(0);
        List<Block> moved = Events.blocks((int[]) args.get(2));
        BlockPistonEvent event = args.flag(3) ? new BlockPistonExtendEvent(block, moved, Cell.side(args.number(1)))
            : new BlockPistonRetractEvent(block, moved, Cell.side(args.number(1)));

        return Events.cancelled(Events.fire(event));
    }
}
