package gravel;

import java.net.InetSocketAddress;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.stream.Collectors;
import org.bukkit.Location;
import org.bukkit.TreeType;
import org.bukkit.block.BlockState;
import org.bukkit.entity.LightningStrike;
import org.bukkit.entity.Player;
import org.bukkit.event.server.MapInitializeEvent;
import org.bukkit.event.server.ServerCommandEvent;
import org.bukkit.event.server.ServerListPingEvent;
import org.bukkit.event.weather.LightningStrikeEvent;
import org.bukkit.event.weather.ThunderChangeEvent;
import org.bukkit.event.weather.WeatherChangeEvent;
import org.bukkit.event.world.ChunkLoadEvent;
import org.bukkit.event.world.ChunkPopulateEvent;
import org.bukkit.event.world.ChunkUnloadEvent;
import org.bukkit.event.world.PortalCreateEvent;
import org.bukkit.event.world.SpawnChangeEvent;
import org.bukkit.event.world.StructureGrowEvent;
import org.bukkit.event.world.WorldSaveEvent;
import org.bukkit.util.CachedServerIcon;

final class WorldEvents {
    private WorldEvents() {
    }

    static void register() {
        Events.raw("chunk_load", WorldEvents::load, ChunkLoadEvent.class, ChunkPopulateEvent.class);
        Events.add("chunk_unload", ChunkUnloadEvent.class,
            args -> new ChunkUnloadEvent(Realm.of(args.number(0)).getChunkAt(args.number(1), args.number(2))));
        Events.add("weather", WeatherChangeEvent.class, args -> new WeatherChangeEvent(Realm.of(0), args.flag(0)));
        Events.add("thunder", ThunderChangeEvent.class, args -> new ThunderChangeEvent(Realm.of(0), args.flag(0)));
        Events.raw("lightning", WorldEvents::strike, LightningStrikeEvent.class);
        Events.raw("tree", WorldEvents::tree, StructureGrowEvent.class);
        Events.add("portal_create", PortalCreateEvent.class, args -> new PortalCreateEvent(Events.blocks((int[]) args.get(0)),
            Realm.of(((int[]) args.get(0))[0]), PortalCreateEvent.CreateReason.valueOf(args.text(1))));
        Events.add("spawn_change", SpawnChangeEvent.class, args -> new SpawnChangeEvent(args.location(0).getWorld(), args.location(0)));
        Events.raw("save", args -> {
            Realm.all().forEach(world -> Events.fire(new WorldSaveEvent(world)));
            return null;
        }, WorldSaveEvent.class);
        Events.raw("ping", WorldEvents::ping, ServerListPingEvent.class);
        Events.add("console_command", ServerCommandEvent.class, args -> new ServerCommandEvent(Doorway.server().console, args.text(0)),
            event -> Events.unless(event, event.getCommand()));
        Events.add("map", MapInitializeEvent.class, args -> new MapInitializeEvent(Sheet.of(args.number(0))));
    }

    private static Object load(Args args) {
        Piece chunk = (Piece) Realm.of(args.number(0)).getChunkAt(args.number(1), args.number(2));
        boolean fresh = args.flag(3);
        Events.fire(new ChunkLoadEvent(chunk, fresh));
        if(fresh) {
            Events.fire(new ChunkPopulateEvent(chunk));
        }

        return null;
    }

    private static Object strike(Args args) {
        Location spot = args.location(0);

        return Events.cancelled(Events.fire(new LightningStrikeEvent(spot.getWorld(), (LightningStrike) Beings.bolt(spot))));
    }

    private static Object tree(Args args) {
        List<int[]> placed = args.list(4);
        List<BlockState> blocks = placed.stream().map(spot -> Events.future(Realm.blockFrom(spot), spot[4])).collect(Collectors.toList());
        StructureGrowEvent event = new StructureGrowEvent(args.location(0), TreeType.valueOf(args.text(1)), args.flag(2),
            args.get(3) == null ? null : args.person(3), blocks);
        Events.fire(event);
        List<int[]> ret = event.getBlocks().stream().map(state -> (Snapshot) state)
            .map(state -> new int[] {args.number(5), state.getX(), state.getY(), state.getZ(), state.state()}).collect(Collectors.toList());

        return Events.unless(event, ret);
    }

    private static Object ping(Args args) {
        Ping event = Events.fire(new Ping(args));

        return Events.reply("motd", event.getMotd(), "max", event.getMaxPlayers(), "icon", event.icon);
    }

    public static final class Ping extends ServerListPingEvent {
        private String icon;

        Ping(Args args) {
            super(new InetSocketAddress(args.text(0), 0).getAddress(), args.text(1), args.number(2), args.number(3));
        }

        @Override
        public void setServerIcon(CachedServerIcon wanted) {
            icon = wanted == null ? null : ((Central.Picture) wanted).data;
        }

        @Override
        public Iterator<Player> iterator() {
            return Collections.<Player>unmodifiableCollection(Beings.PEOPLE.values()).iterator();
        }
    }
}
