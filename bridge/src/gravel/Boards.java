package gravel;

import java.lang.ref.WeakReference;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;
import java.util.stream.Collectors;
import org.bukkit.Bukkit;
import org.bukkit.OfflinePlayer;
import org.bukkit.scoreboard.DisplaySlot;
import org.bukkit.scoreboard.NameTagVisibility;
import org.bukkit.scoreboard.Objective;
import org.bukkit.scoreboard.Score;
import org.bukkit.scoreboard.Scoreboard;
import org.bukkit.scoreboard.ScoreboardManager;
import org.bukkit.scoreboard.Team;

public final class Boards implements Scoreboard {
    static final ScoreboardManager MANAGER = new ScoreboardManager() {
        @Override
        public Scoreboard getMainScoreboard() {
            return MAIN;
        }

        @Override
        public Scoreboard getNewScoreboard() {
            Boards ret = new Boards(Host.number("board.create"));
            Trash.watch(ret, "board.drop", ret.id);
            KNOWN.values().removeIf(known -> known.get() == null);
            KNOWN.put(ret.id, new WeakReference<>(ret));

            return ret;
        }
    };
    private static final Boards MAIN = new Boards(0);
    private static final Map<Integer, WeakReference<Boards>> KNOWN = new ConcurrentHashMap<>();
    private static final Map<UUID, Boards> USED = new ConcurrentHashMap<>();
    private static final DisplaySlot[] SLOTS = {DisplaySlot.PLAYER_LIST, DisplaySlot.SIDEBAR, DisplaySlot.BELOW_NAME};
    final int id;

    private Boards(int id) {
        this.id = id;
    }

    static Boards of(int id) {
        WeakReference<Boards> known = KNOWN.get(id);
        Boards ret = known == null ? null : known.get();

        return ret == null ? MAIN : ret;
    }

    static void keep(UUID who, Boards board) {
        if(board == null) {
            USED.remove(who);
            return;
        }

        USED.put(who, board);
    }

    private static int indexOf(DisplaySlot slot) {
        for(int idx = 0; idx < SLOTS.length; idx++) {
            if(SLOTS[idx] == slot) {
                return idx;
            }
        }

        throw new IllegalArgumentException("Unknown slot " + slot);
    }

    private static void check(boolean fine, String problem) {
        if(!fine) {
            throw new IllegalArgumentException(problem);
        }
    }

    private <T> Set<T> wrapped(String call, Function<String, T> wrap) {
        Collection<String> names = Host.call(call, id);

        return names.stream().map(wrap).collect(Collectors.toSet());
    }

    @Override
    public Objective registerNewObjective(String name, String criteria) {
        check(name.length() <= 16, "The name '" + name + "' is longer than the limit of 16 characters");
        check(Host.flag("board.add_goal", id, name, criteria), "An objective of name '" + name + "' already exists");

        return new Goal(this, name);
    }

    @Override
    public Objective getObjective(String name) {
        return Host.call("goal.get", id, name, "title") == null ? null : new Goal(this, name);
    }

    @Override
    public Set<Objective> getObjectivesByCriteria(String criteria) {
        return getObjectives().stream().filter(goal -> goal.getCriteria().equals(criteria)).collect(Collectors.toSet());
    }

    @Override
    public Set<Objective> getObjectives() {
        return wrapped("board.goals", name -> new Goal(this, name));
    }

    @Override
    public Objective getObjective(DisplaySlot slot) {
        String name = Host.call("board.shown", id, indexOf(slot));

        return name == null ? null : new Goal(this, name);
    }

    @Override
    public Set<Score> getScores(OfflinePlayer player) {
        return getScores(player.getName());
    }

    @Override
    public Set<Score> getScores(String entry) {
        return getObjectives().stream().map(goal -> goal.getScore(entry)).collect(Collectors.toSet());
    }

    @Override
    public void resetScores(OfflinePlayer player) {
        resetScores(player.getName());
    }

    @Override
    public void resetScores(String entry) {
        Host.post("board.reset", id, entry);
    }

    @Override
    public Team getPlayerTeam(OfflinePlayer player) {
        return getEntryTeam(player.getName());
    }

    @Override
    public Team getEntryTeam(String entry) {
        String name = Host.call("board.team_of", id, entry);

        return name == null ? null : new Side(this, name);
    }

    @Override
    public Team getTeam(String name) {
        return Host.call("team.get", id, name, "title") == null ? null : new Side(this, name);
    }

    @Override
    public Set<Team> getTeams() {
        return wrapped("board.teams", name -> new Side(this, name));
    }

    @Override
    public Team registerNewTeam(String name) {
        check(name.length() <= 16, "Team name '" + name + "' is longer than the limit of 16 characters");
        check(Host.flag("board.add_team", id, name), "Team name '" + name + "' is already in use");

        return new Side(this, name);
    }

    @Override
    public Set<OfflinePlayer> getPlayers() {
        return people(getEntries());
    }

    private static Set<OfflinePlayer> people(Set<String> names) {
        return names.stream().map(Bukkit::getOfflinePlayer).collect(Collectors.toSet());
    }

    @Override
    public Set<String> getEntries() {
        return wrapped("board.entries", entry -> entry);
    }

    @Override
    public void clearSlot(DisplaySlot slot) {
        Host.post("board.show", id, indexOf(slot), null);
    }

    private abstract static class Part {
        final Boards board;
        final String name;
        private final String kind;

        Part(Boards board, String kind, String name) {
            this.board = board;
            this.kind = kind;
            this.name = name;
        }

        <T> T get(String key) {
            T ret = Host.call(kind + ".get", board.id, name, key);
            if(ret == null) {
                throw new IllegalStateException("Unregistered scoreboard component");
            }

            return ret;
        }

        void set(String key, Object value) {
            Host.post(kind + ".set", board.id, name, key, value);
        }

        public String getName() {
            get("title");

            return name;
        }

        public String getDisplayName() {
            return get("title");
        }

        public void setDisplayName(String title) {
            check(title.length() <= 32, "Display name '" + title + "' is longer than the limit of 32 characters");
            set("title", title);
        }

        public Scoreboard getScoreboard() {
            return board;
        }

        public void unregister() {
            get("title");
            Host.post(kind + ".remove", board.id, name);
        }

        @Override
        public boolean equals(Object other) {
            if(other == null || other.getClass() != getClass()) {
                return false;
            }

            Part part = (Part) other;

            return part.board == board && part.name.equals(name);
        }

        @Override
        public int hashCode() {
            return name.hashCode() * 31 + board.id;
        }
    }

    public static final class Goal extends Part implements Objective {
        Goal(Boards board, String name) {
            super(board, "goal", name);
        }

        @Override
        public String getCriteria() {
            return get("criteria");
        }

        @Override
        public boolean isModifiable() {
            return !getCriteria().equals("health");
        }

        @Override
        public void setDisplaySlot(DisplaySlot slot) {
            for(int idx = 0; idx < SLOTS.length; idx++) {
                if(name.equals(Host.call("board.shown", board.id, idx))) {
                    Host.post("board.show", board.id, idx, null);
                }
            }

            if(slot != null) {
                Host.post("board.show", board.id, indexOf(slot), name);
            }
        }

        @Override
        public DisplaySlot getDisplaySlot() {
            for(DisplaySlot slot : SLOTS) {
                if(name.equals(Host.call("board.shown", board.id, indexOf(slot)))) {
                    return slot;
                }
            }

            return null;
        }

        @Override
        public Score getScore(OfflinePlayer player) {
            return getScore(player.getName());
        }

        @Override
        public Score getScore(String entry) {
            check(entry.length() <= 40, "Score '" + entry + "' is longer than the limit of 40 characters");

            return new Mark(this, entry);
        }
    }

    public static final class Mark implements Score {
        private final Goal goal;
        private final String entry;

        Mark(Goal goal, String entry) {
            this.goal = goal;
            this.entry = entry;
        }

        @Override
        public OfflinePlayer getPlayer() {
            return Bukkit.getOfflinePlayer(entry);
        }

        @Override
        public String getEntry() {
            return entry;
        }

        @Override
        public Objective getObjective() {
            return goal;
        }

        private Object saved() {
            return Host.call("score.get", goal.board.id, entry, goal.name);
        }

        @Override
        public int getScore() {
            return Nbt.number(saved(), 0);
        }

        @Override
        public void setScore(int value) {
            Host.post("score.set", goal.board.id, entry, goal.name, value);
        }

        @Override
        public boolean isScoreSet() {
            return saved() != null;
        }

        @Override
        public Scoreboard getScoreboard() {
            return goal.board;
        }

        @Override
        public boolean equals(Object other) {
            return other instanceof Mark && ((Mark) other).goal.equals(goal) && ((Mark) other).entry.equals(entry);
        }

        @Override
        public int hashCode() {
            return goal.hashCode() * 31 + entry.hashCode();
        }
    }

    public static final class Side extends Part implements Team {
        Side(Boards board, String name) {
            super(board, "team", name);
        }

        private void setPart(String key, String value) {
            check(value.length() <= 32, "'" + value + "' is longer than the limit of 32 characters");
            set(key, value);
        }

        @Override
        public String getPrefix() {
            return get("prefix");
        }

        @Override
        public void setPrefix(String prefix) {
            setPart("prefix", prefix);
        }

        @Override
        public String getSuffix() {
            return get("suffix");
        }

        @Override
        public void setSuffix(String suffix) {
            setPart("suffix", suffix);
        }

        @Override
        public boolean allowFriendlyFire() {
            return Nbt.flag(get("friendly_fire"));
        }

        @Override
        public void setAllowFriendlyFire(boolean allowed) {
            set("friendly_fire", allowed);
        }

        @Override
        public boolean canSeeFriendlyInvisibles() {
            return Nbt.flag(get("see_invisible"));
        }

        @Override
        public void setCanSeeFriendlyInvisibles(boolean seen) {
            set("see_invisible", seen);
        }

        @Override
        public NameTagVisibility getNameTagVisibility() {
            switch(this.<String>get("name_tags")) {
                case "never":
                    return NameTagVisibility.NEVER;
                case "hideForOtherTeams":
                    return NameTagVisibility.HIDE_FOR_OTHER_TEAMS;
                case "hideForOwnTeam":
                    return NameTagVisibility.HIDE_FOR_OWN_TEAM;
                default:
                    return NameTagVisibility.ALWAYS;
            }
        }

        @Override
        public void setNameTagVisibility(NameTagVisibility shown) {
            String[] names = {"always", "never", "hideForOtherTeams", "hideForOwnTeam"};
            set("name_tags", names[shown.ordinal()]);
        }

        @Override
        public Set<OfflinePlayer> getPlayers() {
            return people(getEntries());
        }

        @Override
        public Set<String> getEntries() {
            return new HashSet<>(this.<List<String>>get("members"));
        }

        @Override
        public int getSize() {
            return getEntries().size();
        }

        @Override
        public void addPlayer(OfflinePlayer player) {
            addEntry(player.getName());
        }

        @Override
        public void addEntry(String entry) {
            Host.post("team.join", board.id, name, entry);
        }

        @Override
        public boolean removePlayer(OfflinePlayer player) {
            return removeEntry(player.getName());
        }

        @Override
        public boolean removeEntry(String entry) {
            return Host.flag("team.leave", board.id, name, entry);
        }

        @Override
        public boolean hasPlayer(OfflinePlayer player) {
            return hasEntry(player.getName());
        }

        @Override
        public boolean hasEntry(String entry) {
            return getEntries().contains(entry);
        }
    }
}
