package gravel;

import java.util.Arrays;
import java.util.Collection;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.bukkit.enchantments.Enchantment;
import org.bukkit.enchantments.EnchantmentTarget;
import org.bukkit.inventory.ItemStack;
import org.bukkit.potion.Potion;
import org.bukkit.potion.PotionBrewer;
import org.bukkit.potion.PotionEffect;
import org.bukkit.potion.PotionEffectType;

final class Kinds {
    private static final String[] EFFECTS = {"SPEED", "SLOW", "FAST_DIGGING", "SLOW_DIGGING", "INCREASE_DAMAGE", "HEAL", "HARM", "JUMP",
        "CONFUSION", "REGENERATION", "DAMAGE_RESISTANCE", "FIRE_RESISTANCE", "WATER_BREATHING", "INVISIBILITY", "BLINDNESS",
        "NIGHT_VISION", "HUNGER", "WEAKNESS", "POISON", "WITHER", "HEALTH_BOOST", "ABSORPTION", "SATURATION"};
    private static final Set<String> HALVED = new HashSet<>(Arrays.asList("SLOW", "SLOW_DIGGING", "HARM", "CONFUSION", "REGENERATION",
        "BLINDNESS", "HUNGER", "WEAKNESS", "POISON", "WITHER"));
    private static final Set<String> INSTANT = new HashSet<>(Arrays.asList("HEAL", "HARM", "SATURATION"));

    private Kinds() {
    }

    static void register() {
        for(Object entry : Host.<List<Object>>call("kinds.enchantments")) {
            Enchantment.registerEnchantment(new Charm(Nbt.map(entry)));
        }

        Enchantment.stopAcceptingRegistrations();
        for(int id = 1; id <= EFFECTS.length; id++) {
            PotionEffectType.registerPotionEffectType(new Effect(id, EFFECTS[id - 1]));
        }

        PotionEffectType.stopAcceptingRegistrations();
        Potion.setPotionBrewer(new Brewer());
    }

    public static final class Charm extends Enchantment {
        private static final Map<Integer, String> NAMES = names();
        private final int most;
        private final String target;
        private final List<Integer> enemies;

        Charm(Map<String, Object> saved) {
            super(Nbt.number(saved.get("id"), 0));
            most = Nbt.number(saved.get("max"), 1);
            target = (String) saved.get("target");
            enemies = Nbt.list(saved.get("enemies"));
        }

        private static Map<Integer, String> names() {
            Map<Integer, String> ret = new java.util.HashMap<>();
            String[] armor = {"PROTECTION_ENVIRONMENTAL", "PROTECTION_FIRE", "PROTECTION_FALL", "PROTECTION_EXPLOSIONS",
                "PROTECTION_PROJECTILE", "OXYGEN", "WATER_WORKER", "THORNS", "DEPTH_STRIDER"};
            String[] weapon = {"DAMAGE_ALL", "DAMAGE_UNDEAD", "DAMAGE_ARTHROPODS", "KNOCKBACK", "FIRE_ASPECT", "LOOT_BONUS_MOBS"};
            String[] tool = {"DIG_SPEED", "SILK_TOUCH", "DURABILITY", "LOOT_BONUS_BLOCKS"};
            String[] bow = {"ARROW_DAMAGE", "ARROW_KNOCKBACK", "ARROW_FIRE", "ARROW_INFINITE"};
            String[] rod = {"LUCK", "LURE"};
            int[] starts = {0, 16, 32, 48, 61};
            String[][] groups = {armor, weapon, tool, bow, rod};
            for(int group = 0; group < groups.length; group++) {
                for(int idx = 0; idx < groups[group].length; idx++) {
                    ret.put(starts[group] + idx, groups[group][idx]);
                }
            }

            return ret;
        }

        @Override
        public String getName() {
            return NAMES.getOrDefault(getId(), "UNKNOWN_ENCHANT_" + getId());
        }

        @Override
        public int getMaxLevel() {
            return most;
        }

        @Override
        public int getStartLevel() {
            return 1;
        }

        @Override
        public EnchantmentTarget getItemTarget() {
            switch(target) {
                case "armor":
                    return EnchantmentTarget.ARMOR;
                case "armor_feet":
                    return EnchantmentTarget.ARMOR_FEET;
                case "armor_head":
                    return EnchantmentTarget.ARMOR_HEAD;
                case "armor_chest":
                    return EnchantmentTarget.ARMOR_TORSO;
                case "weapon":
                    return EnchantmentTarget.WEAPON;
                case "digger":
                    return EnchantmentTarget.TOOL;
                case "bow":
                    return EnchantmentTarget.BOW;
                case "fishing_rod":
                    return EnchantmentTarget.FISHING_ROD;
                default:
                    return EnchantmentTarget.ALL;
            }
        }

        @Override
        public boolean conflictsWith(Enchantment other) {
            return enemies.contains(other.getId());
        }

        @Override
        public boolean canEnchantItem(ItemStack stack) {
            return Host.flag("kinds.fits", getId(), stack.getTypeId());
        }
    }

    public static final class Effect extends PotionEffectType {
        private final String name;

        Effect(int id, String name) {
            super(id);
            this.name = name;
        }

        @Override
        public double getDurationModifier() {
            return HALVED.contains(name) ? 0.5 : 1.0;
        }

        @Override
        public String getName() {
            return name;
        }

        @Override
        public boolean isInstant() {
            return INSTANT.contains(name);
        }
    }

    public static final class Brewer implements PotionBrewer {
        @Override
        public PotionEffect createEffect(PotionEffectType kind, int duration, int amplifier) {
            return new PotionEffect(kind, kind.isInstant() ? 1 : (int) (duration * kind.getDurationModifier()), amplifier);
        }

        @Override
        public Collection<PotionEffect> getEffectsFromDamage(int damage) {
            return Metas.readEffects(Host.call("kinds.potion", damage));
        }
    }
}
