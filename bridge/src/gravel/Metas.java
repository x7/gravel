package gravel;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.stream.Collectors;
import net.md_5.bungee.api.chat.BaseComponent;
import net.md_5.bungee.api.chat.TextComponent;
import net.md_5.bungee.chat.ComponentSerializer;
import org.bukkit.Color;
import org.bukkit.DyeColor;
import org.bukkit.FireworkEffect;
import org.bukkit.Material;
import org.bukkit.block.BlockState;
import org.bukkit.block.banner.Pattern;
import org.bukkit.block.banner.PatternType;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.inventory.meta.BannerMeta;
import org.bukkit.inventory.meta.BlockStateMeta;
import org.bukkit.inventory.meta.BookMeta;
import org.bukkit.inventory.meta.EnchantmentStorageMeta;
import org.bukkit.inventory.meta.FireworkEffectMeta;
import org.bukkit.inventory.meta.FireworkMeta;
import org.bukkit.inventory.meta.LeatherArmorMeta;
import org.bukkit.inventory.meta.MapMeta;
import org.bukkit.inventory.meta.PotionMeta;
import org.bukkit.inventory.meta.SkullMeta;
import org.bukkit.potion.PotionEffect;
import org.bukkit.potion.PotionEffectType;

final class Metas {
    private static final String ENTITY = "BlockEntityTag";

    private Metas() {
    }

    static java.util.Map<String, Object> writeEffect(PotionEffect effect) {
        java.util.Map<String, Object> ret = new LinkedHashMap<>();
        ret.put("Id", (byte) effect.getType().getId());
        ret.put("Amplifier", (byte) effect.getAmplifier());
        ret.put("Duration", effect.getDuration());
        ret.put("Ambient", (byte) (effect.isAmbient() ? 1 : 0));
        ret.put("ShowParticles", (byte) (effect.hasParticles() ? 1 : 0));

        return ret;
    }

    static PotionEffect readEffect(Object value) {
        java.util.Map<String, Object> saved = Nbt.map(value);
        PotionEffectType kind = PotionEffectType.getById(Nbt.number(saved.get("Id"), 0) & 255);
        if(kind == null) {
            return null;
        }

        boolean particles = Nbt.number(saved.get("ShowParticles"), 1) != 0;

        return new PotionEffect(kind, Nbt.number(saved.get("Duration"), 0), Nbt.number(saved.get("Amplifier"), 0) & 255,
            Nbt.flag(saved.get("Ambient")), particles);
    }

    static List<PotionEffect> readEffects(Object value) {
        return Nbt.list(value).stream().map(Metas::readEffect).filter(effect -> effect != null).collect(Collectors.toList());
    }

    public static final class Skull extends Meta implements SkullMeta {
        private static final String OWNER = "SkullOwner";

        Skull(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        @Override
        public String getOwner() {
            Object owner = tag.get(OWNER);

            return owner instanceof String ? (String) owner : (String) part(OWNER).get("Name");
        }

        @Override
        public boolean hasOwner() {
            return getOwner() != null;
        }

        @Override
        public boolean setOwner(String owner) {
            put(OWNER, owner == null ? null : Host.call("skull.profile", owner));

            return true;
        }

        @Override
        public Skull clone() {
            return (Skull) copy();
        }

        @Override
        void load(java.util.Map<String, Object> saved) {
            if(saved.get("skull-owner") instanceof String) {
                setOwner((String) saved.get("skull-owner"));
            }
        }
    }

    public static final class Book extends Meta implements BookMeta {
        Book(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        private String encode(String page) {
            String text = page == null ? "" : page;

            return material == Material.WRITTEN_BOOK ? ComponentSerializer.toString(TextComponent.fromLegacyText(text)) : text;
        }

        private String decode(String page) {
            if(material != Material.WRITTEN_BOOK) {
                return page;
            }

            try {
                return BaseComponent.toLegacyText(ComponentSerializer.parse(page));
            }
            catch(RuntimeException notJson) {
                return page;
            }
        }

        private List<String> pages() {
            return new ArrayList<>(Nbt.<String>list(tag.get("pages")));
        }

        @Override
        public boolean hasTitle() {
            return tag.containsKey("title");
        }

        @Override
        public String getTitle() {
            return (String) tag.get("title");
        }

        @Override
        public boolean setTitle(String title) {
            if(title != null && title.length() > 32) {
                return false;
            }

            put("title", title);

            return true;
        }

        @Override
        public boolean hasAuthor() {
            return tag.containsKey("author");
        }

        @Override
        public String getAuthor() {
            return (String) tag.get("author");
        }

        @Override
        public void setAuthor(String author) {
            put("author", author);
        }

        @Override
        public boolean hasPages() {
            return !pages().isEmpty();
        }

        @Override
        public String getPage(int page) {
            return decode(pages().get(page - 1));
        }

        @Override
        public void setPage(int page, String text) {
            List<String> pages = pages();
            pages.set(page - 1, encode(text));
            put("pages", pages);
        }

        @Override
        public List<String> getPages() {
            return pages().stream().map(this::decode).collect(Collectors.toList());
        }

        @Override
        public void setPages(List<String> pages) {
            put("pages", pages.stream().map(this::encode).collect(Collectors.toList()));
        }

        @Override
        public void setPages(String... pages) {
            setPages(Arrays.asList(pages));
        }

        @Override
        public void addPage(String... added) {
            List<String> pages = pages();
            Arrays.stream(added).map(this::encode).forEach(pages::add);
            put("pages", pages);
        }

        @Override
        public int getPageCount() {
            return pages().size();
        }

        @Override
        public Book clone() {
            return (Book) copy();
        }

        @Override
        void load(java.util.Map<String, Object> saved) {
            if(saved.containsKey("title")) {
                setTitle((String) saved.get("title"));
            }

            if(saved.containsKey("author")) {
                setAuthor((String) saved.get("author"));
            }

            if(saved.containsKey("pages")) {
                setPages(Nbt.<String>list(saved.get("pages")));
            }
        }
    }

    public static final class Leather extends Meta implements LeatherArmorMeta {
        Leather(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        @Override
        public Color getColor() {
            Object color = part("display").get("color");

            return color == null ? Items.FACTORY.getDefaultLeatherColor() : Color.fromRGB(Nbt.number(color, 0) & 0xffffff);
        }

        @Override
        public void setColor(Color color) {
            putInside("display", "color", color == null ? null : color.asRGB());
        }

        @Override
        public Leather clone() {
            return (Leather) copy();
        }

        @Override
        void load(java.util.Map<String, Object> saved) {
            if(saved.get("color") instanceof Color) {
                setColor((Color) saved.get("color"));
            }
        }
    }

    public static final class Potion extends Meta implements PotionMeta {
        private static final String EFFECTS = "CustomPotionEffects";

        Potion(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        private boolean store(List<PotionEffect> effects) {
            put(EFFECTS, effects.stream().map(Metas::writeEffect).collect(Collectors.toList()));

            return true;
        }

        @Override
        public boolean hasCustomEffects() {
            return tag.containsKey(EFFECTS);
        }

        @Override
        public List<PotionEffect> getCustomEffects() {
            return readEffects(tag.get(EFFECTS));
        }

        @Override
        public boolean addCustomEffect(PotionEffect effect, boolean overwrite) {
            List<PotionEffect> effects = getCustomEffects();
            boolean known = effects.stream().anyMatch(other -> other.getType().equals(effect.getType()));
            if(known && !overwrite) {
                return false;
            }

            effects.removeIf(other -> other.getType().equals(effect.getType()));
            effects.add(effect);

            return store(effects);
        }

        @Override
        public boolean removeCustomEffect(PotionEffectType kind) {
            List<PotionEffect> effects = getCustomEffects();

            return effects.removeIf(effect -> effect.getType().equals(kind)) && store(effects);
        }

        @Override
        public boolean hasCustomEffect(PotionEffectType kind) {
            return getCustomEffects().stream().anyMatch(effect -> effect.getType().equals(kind));
        }

        @Override
        public boolean setMainEffect(PotionEffectType kind) {
            List<PotionEffect> effects = getCustomEffects();
            effects.sort((first, second) -> Boolean.compare(second.getType().equals(kind), first.getType().equals(kind)));

            return hasCustomEffect(kind) && store(effects);
        }

        @Override
        public boolean clearCustomEffects() {
            return tag.remove(EFFECTS) != null;
        }

        @Override
        public Potion clone() {
            return (Potion) copy();
        }

        @Override
        void load(java.util.Map<String, Object> saved) {
            for(Object effect : Nbt.list(saved.get("custom-effects"))) {
                addCustomEffect((PotionEffect) effect, true);
            }
        }
    }

    public static final class EnchantedBook extends Meta implements EnchantmentStorageMeta {
        EnchantedBook(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        @Override
        public boolean hasStoredEnchants() {
            return !getStoredEnchants().isEmpty();
        }

        @Override
        public boolean hasStoredEnchant(Enchantment kind) {
            return getStoredEnchants().containsKey(kind);
        }

        @Override
        public int getStoredEnchantLevel(Enchantment kind) {
            return getStoredEnchants().getOrDefault(kind, 0);
        }

        @Override
        public java.util.Map<Enchantment, Integer> getStoredEnchants() {
            return readEnchants(STORED);
        }

        @Override
        public boolean addStoredEnchant(Enchantment kind, int level, boolean unsafe) {
            return enchant(STORED, kind, level, unsafe);
        }

        @Override
        public boolean removeStoredEnchant(Enchantment kind) {
            return disenchant(STORED, kind);
        }

        @Override
        public boolean hasConflictingStoredEnchant(Enchantment kind) {
            return getStoredEnchants().keySet().stream().anyMatch(kind::conflictsWith);
        }

        @Override
        public EnchantedBook clone() {
            return (EnchantedBook) copy();
        }

        @Override
        void load(java.util.Map<String, Object> saved) {
            Saved.enchants(saved.get("stored-enchants")).forEach((kind, level) -> addStoredEnchant(kind, level, true));
        }
    }

    private static int[] rgb(List<Color> colors) {
        return colors.stream().mapToInt(Color::asRGB).toArray();
    }

    private static List<Color> colors(Object value) {
        int[] parts = value instanceof int[] ? (int[]) value : new int[0];

        return Arrays.stream(parts).mapToObj(part -> Color.fromRGB(part & 0xffffff)).collect(Collectors.toList());
    }

    private static final List<FireworkEffect.Type> SHAPES = Arrays.asList(FireworkEffect.Type.BALL, FireworkEffect.Type.BALL_LARGE,
        FireworkEffect.Type.STAR, FireworkEffect.Type.CREEPER, FireworkEffect.Type.BURST);

    private static java.util.Map<String, Object> writeBurst(FireworkEffect effect) {
        java.util.Map<String, Object> ret = new LinkedHashMap<>();
        ret.put("Type", (byte) SHAPES.indexOf(effect.getType()));
        ret.put("Flicker", effect.hasFlicker());
        ret.put("Trail", effect.hasTrail());
        ret.put("Colors", rgb(effect.getColors()));
        ret.put("FadeColors", rgb(effect.getFadeColors()));

        return ret;
    }

    private static FireworkEffect readBurst(Object value) {
        java.util.Map<String, Object> saved = Nbt.map(value);
        List<Color> main = colors(saved.get("Colors"));
        FireworkEffect.Type shape = SHAPES.get(Math.floorMod(Nbt.number(saved.get("Type"), 0), SHAPES.size()));

        return FireworkEffect.builder().with(shape).flicker(Nbt.flag(saved.get("Flicker"))).trail(Nbt.flag(saved.get("Trail")))
            .withColor(main.isEmpty() ? Arrays.asList(Color.BLACK) : main).withFade(colors(saved.get("FadeColors"))).build();
    }

    public static final class Rocket extends Meta implements FireworkMeta {
        private static final String GROUP = "Fireworks";
        private static final String BURSTS = "Explosions";

        Rocket(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        private List<Object> bursts() {
            return new ArrayList<>(Nbt.list(part(GROUP).get(BURSTS)));
        }

        @Override
        public void addEffect(FireworkEffect effect) {
            List<Object> bursts = bursts();
            bursts.add(writeBurst(effect));
            putInside(GROUP, BURSTS, bursts);
        }

        @Override
        public void addEffects(FireworkEffect... effects) {
            addEffects(Arrays.asList(effects));
        }

        @Override
        public void addEffects(Iterable<FireworkEffect> effects) {
            effects.forEach(this::addEffect);
        }

        @Override
        public List<FireworkEffect> getEffects() {
            return bursts().stream().map(Metas::readBurst).collect(Collectors.toList());
        }

        @Override
        public int getEffectsSize() {
            return bursts().size();
        }

        @Override
        public void removeEffect(int index) {
            List<Object> bursts = bursts();
            bursts.remove(index);
            putInside(GROUP, BURSTS, bursts);
        }

        @Override
        public void clearEffects() {
            putInside(GROUP, BURSTS, null);
        }

        @Override
        public boolean hasEffects() {
            return !bursts().isEmpty();
        }

        @Override
        public int getPower() {
            return Nbt.number(part(GROUP).get("Flight"), 0);
        }

        @Override
        public void setPower(int power) {
            putInside(GROUP, "Flight", (byte) power);
        }

        @Override
        public Rocket clone() {
            return (Rocket) copy();
        }

        @Override
        void load(java.util.Map<String, Object> saved) {
            Nbt.<FireworkEffect>list(saved.get("firework-effects")).forEach(this::addEffect);
            if(saved.containsKey("power")) {
                setPower(Nbt.number(saved.get("power"), 0));
            }
        }
    }

    public static final class Charge extends Meta implements FireworkEffectMeta {
        Charge(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        @Override
        public void setEffect(FireworkEffect effect) {
            put("Explosion", effect == null ? null : writeBurst(effect));
        }

        @Override
        public boolean hasEffect() {
            return tag.containsKey("Explosion");
        }

        @Override
        public FireworkEffect getEffect() {
            return hasEffect() ? readBurst(tag.get("Explosion")) : null;
        }

        @Override
        public Charge clone() {
            return (Charge) copy();
        }

        @Override
        void load(java.util.Map<String, Object> saved) {
            if(saved.get("firework-effect") instanceof FireworkEffect) {
                setEffect((FireworkEffect) saved.get("firework-effect"));
            }
        }
    }

    public static final class Map extends Meta implements MapMeta {
        Map(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        @Override
        public boolean isScaling() {
            return Nbt.flag(tag.get("map_is_scaling"));
        }

        @Override
        public void setScaling(boolean scaling) {
            put("map_is_scaling", scaling ? (Object) (byte) 1 : null);
        }

        @Override
        public Map clone() {
            return (Map) copy();
        }
    }

    static List<Pattern> readPatterns(java.util.Map<String, Object> entity) {
        List<Pattern> ret = new ArrayList<>();
        for(Object entry : Nbt.list(entity.get("Patterns"))) {
            java.util.Map<String, Object> saved = Nbt.map(entry);
            DyeColor color = DyeColor.getByDyeData((byte) Nbt.number(saved.get("Color"), 0));
            ret.add(new Pattern(color, PatternType.getByIdentifier((String) saved.get("Pattern"))));
        }

        return ret;
    }

    static List<Object> writePatterns(List<Pattern> patterns) {
        List<Object> ret = new ArrayList<>();
        for(Pattern pattern : patterns) {
            java.util.Map<String, Object> entry = new LinkedHashMap<>();
            entry.put("Color", (int) pattern.getColor().getDyeData());
            entry.put("Pattern", pattern.getPattern().getIdentifier());
            ret.add(entry);
        }

        return ret;
    }

    public static final class Banner extends Meta implements BannerMeta {
        Banner(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        @Override
        public DyeColor getBaseColor() {
            Object base = part(ENTITY).get("Base");

            return base == null ? null : DyeColor.getByDyeData((byte) Nbt.number(base, 0));
        }

        @Override
        public void setBaseColor(DyeColor color) {
            putInside(ENTITY, "Base", color == null ? null : (int) color.getDyeData());
        }

        @Override
        public List<Pattern> getPatterns() {
            return readPatterns(part(ENTITY));
        }

        @Override
        public void setPatterns(List<Pattern> patterns) {
            putInside(ENTITY, "Patterns", writePatterns(patterns));
        }

        @Override
        public void addPattern(Pattern pattern) {
            List<Pattern> patterns = getPatterns();
            patterns.add(pattern);
            setPatterns(patterns);
        }

        @Override
        public Pattern getPattern(int index) {
            return getPatterns().get(index);
        }

        @Override
        public Pattern removePattern(int index) {
            List<Pattern> patterns = getPatterns();
            Pattern ret = patterns.remove(index);
            setPatterns(patterns);

            return ret;
        }

        @Override
        public void setPattern(int index, Pattern pattern) {
            List<Pattern> patterns = getPatterns();
            patterns.set(index, pattern);
            setPatterns(patterns);
        }

        @Override
        public int numberOfPatterns() {
            return getPatterns().size();
        }
    }

    public static final class Block extends Meta implements BlockStateMeta {
        Block(Material material, java.util.Map<String, Object> tag) {
            super(material, tag);
        }

        @Override
        public boolean hasBlockState() {
            return tag.containsKey(ENTITY);
        }

        @Override
        public BlockState getBlockState() {
            return Snapshot.loose(material, Nbt.map(Nbt.copy(part(ENTITY))));
        }

        @Override
        public void setBlockState(BlockState state) {
            put(ENTITY, ((Snapshot) state).data);
        }
    }
}
