package gravel;

import java.util.Date;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;
import org.bukkit.BanEntry;
import org.bukkit.BanList;

public final class Bans implements BanList {
    private final Type type;

    Bans(Type type) {
        this.type = type;
    }

    private Set<BanEntry> read() {
        List<Object> saved = Host.call("bans.all", type.name());

        return saved.stream().map(entry -> new Entry(Nbt.map(entry))).collect(Collectors.toSet());
    }

    @Override
    public BanEntry getBanEntry(String target) {
        return read().stream().filter(entry -> entry.getTarget().equalsIgnoreCase(target)).findFirst().orElse(null);
    }

    @Override
    public BanEntry addBan(String target, String reason, Date expires, String source) {
        Map<String, Object> saved = new LinkedHashMap<>();
        saved.put("target", target);
        saved.put("created", System.currentTimeMillis());
        Entry ret = new Entry(saved);
        ret.setReason(reason);
        ret.setSource(source);
        ret.setExpiration(expires);
        ret.save();

        return ret;
    }

    @Override
    public Set<BanEntry> getBanEntries() {
        return read();
    }

    @Override
    public boolean isBanned(String target) {
        return getBanEntry(target) != null;
    }

    @Override
    public void pardon(String target) {
        Host.call("bans.remove", type.name(), target);
    }

    public final class Entry implements BanEntry {
        private final Map<String, Object> saved;

        Entry(Map<String, Object> saved) {
            this.saved = saved;
        }

        private Date date(String key) {
            Object ret = saved.get(key);

            return ret == null ? null : new Date(((Number) ret).longValue());
        }

        private void put(String key, Date date) {
            saved.put(key, date == null ? null : date.getTime());
        }

        @Override
        public String getTarget() {
            return (String) saved.get("target");
        }

        @Override
        public Date getCreated() {
            return date("created");
        }

        @Override
        public void setCreated(Date created) {
            put("created", created);
        }

        @Override
        public String getSource() {
            return (String) saved.get("source");
        }

        @Override
        public void setSource(String source) {
            saved.put("source", source);
        }

        @Override
        public Date getExpiration() {
            return date("expires");
        }

        @Override
        public void setExpiration(Date expires) {
            put("expires", expires);
        }

        @Override
        public String getReason() {
            return (String) saved.get("reason");
        }

        @Override
        public void setReason(String reason) {
            saved.put("reason", reason);
        }

        @Override
        public void save() {
            Host.call("bans.add", type.name(), saved);
        }
    }
}
