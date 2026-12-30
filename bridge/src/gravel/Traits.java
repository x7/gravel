package gravel;

import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.bukkit.Art;
import org.bukkit.DyeColor;
import org.bukkit.Material;
import org.bukkit.block.BlockFace;
import org.bukkit.entity.Horse;
import org.bukkit.entity.Ocelot;
import org.bukkit.entity.Rabbit;
import org.bukkit.entity.Skeleton;
import org.bukkit.entity.Villager;
import org.bukkit.material.MaterialData;
import org.bukkit.util.EulerAngle;

final class Traits {
    private static final Map<String, String> TAGS = new HashMap<>();
    private static final List<Rabbit.Type> RABBITS = Arrays.asList(Rabbit.Type.BROWN, Rabbit.Type.WHITE, Rabbit.Type.BLACK,
        Rabbit.Type.BLACK_AND_WHITE, Rabbit.Type.GOLD, Rabbit.Type.SALT_AND_PEPPER);

    static {
        String[] pairs = {
            "Zombie.Baby=IsBaby", "Zombie.Villager=IsVillager", "PigZombie.Anger=Anger", "PigZombie.Angry=Anger", "Creeper.Powered=powered", "Slime.Size=Size-", "Ageable.Age=Age",
            "Ageable.AgeLock=AgeLocked", "Wolf.Angry=Angry", "Wolf.Sitting=Sitting", "Ocelot.Sitting=Sitting", "Pig.Saddle=Saddle",
            "Sheep.Sheared=Sheared", "Horse.Domestication=Temper", "Horse.CarryingChest=ChestedHorse", "Guardian.Elder=Elder",
            "IronGolem.PlayerCreated=PlayerCreated", "ExperienceOrb.Experience=Value", "TNTPrimed.FuseTicks=Fuse",
            "ArmorStand.Arms=ShowArms", "ArmorStand.Small=Small", "ArmorStand.Marker=Marker", "ArmorStand.BasePlate=!NoBasePlate",
            "ArmorStand.Gravity=!NoGravity", "ArmorStand.Visible=!Invisible", "Item.PickupDelay=PickupDelay", "Bat.Awake=!BatFlags",
            "Arrow.Critical=crit", "WitherSkull.Charged=invulnerable", "FallingBlock.DropItem=DropItem",
            "FallingBlock.HurtEntities=HurtEntities"
        };
        for(String pair : pairs) {
            String[] parts = pair.split("=");
            TAGS.put(parts[0], parts[1]);
        }
    }

    private Traits() {
    }

    static Object answer(Being being, Method method, Object[] args) {
        String name = method.getName();
        boolean sets = name.startsWith("set") && args != null && args.length == 1;
        String trait = name.replaceFirst("^(set|get|is|has)", "");
        String owner = method.getDeclaringClass().getSimpleName() + ".";
        String tag = TAGS.get(owner + trait);
        if(tag != null) {
            return sets ? put(being, tag, args[0]) : take(being, tag, method.getReturnType());
        }

        Object ret = special(being, owner + name, args);
        if(ret != null) {
            return ret == Void.TYPE ? null : ret;
        }

        throw new UnsupportedOperationException("Gravel does not have " + owner + name + " yet");
    }

    private static Object put(Being being, String tag, Object value) {
        boolean flipped = tag.startsWith("!");
        Object saved = value instanceof Boolean ? (Object) (byte) ((Boolean) value != flipped ? 1 : 0) : value;
        String name = tag.replaceAll("[!-]", "");
        merge(being, name, tag.endsWith("-") ? (Integer) value - 1 : saved);

        return null;
    }

    private static Object take(Being being, String tag, Class<?> wanted) {
        Object saved = being.tag().get(tag.replaceAll("[!-]", ""));
        if(wanted == boolean.class) {
            return Nbt.flag(saved) != tag.startsWith("!");
        }

        int number = Nbt.number(saved, 0) + (tag.endsWith("-") ? 1 : 0);

        return wanted == short.class ? (Object) (short) number : (Object) number;
    }

    private static void merge(Being being, String name, Object value) {
        Map<String, Object> extra = new LinkedHashMap<>();
        extra.put(name, value);
        Host.post("entity.merge", being.id, extra);
    }

    private static Object store(Being being, String name, Object value) {
        merge(being, name, value);

        return Void.TYPE;
    }

    private static int number(Being being, String name) {
        return Nbt.number(being.tag().get(name), 0);
    }

    private static Object special(Being being, String name, Object[] args) {
        switch(name) {
            case "Ageable.setBaby":
                return store(being, "Age", -24000);
            case "Ageable.setAdult":
                return store(being, "Age", 0);
            case "Ageable.isAdult":
                return number(being, "Age") >= 0;
            case "Ageable.canBreed":
                return number(being, "Age") == 0;
            case "Ageable.setBreed":
                return store(being, "Age", (Boolean) args[0] ? 0 : 6000);
            case "Villager.getProfession":
                return Villager.Profession.getProfession(number(being, "Profession"));
            case "Villager.setProfession":
                return store(being, "Profession", ((Villager.Profession) args[0]).getId());
            case "Skeleton.getSkeletonType":
                return Skeleton.SkeletonType.getType(number(being, "SkeletonType"));
            case "Skeleton.setSkeletonType":
                return store(being, "SkeletonType", (byte) ((Skeleton.SkeletonType) args[0]).getId());
            case "Colorable.getColor":
                return DyeColor.getByWoolData((byte) number(being, "Color"));
            case "Colorable.setColor":
                return store(being, "Color", ((DyeColor) args[0]).getWoolData());
            case "Wolf.getCollarColor":
                return DyeColor.getByDyeData((byte) number(being, "CollarColor"));
            case "Wolf.setCollarColor":
                return store(being, "CollarColor", ((DyeColor) args[0]).getDyeData());
            case "Ocelot.getCatType":
                return Ocelot.Type.getType(number(being, "CatType"));
            case "Ocelot.setCatType":
                return store(being, "CatType", ((Ocelot.Type) args[0]).getId());
            case "Rabbit.getRabbitType":
                int kind = number(being, "RabbitType");
                return kind == 99 ? Rabbit.Type.THE_KILLER_BUNNY : RABBITS.get(Math.min(kind, RABBITS.size() - 1));
            case "Rabbit.setRabbitType":
                return store(being, "RabbitType", args[0] == Rabbit.Type.THE_KILLER_BUNNY ? 99 : RABBITS.indexOf(args[0]));
            case "Horse.getVariant":
                return Horse.Variant.values()[number(being, "Type")];
            case "Horse.setVariant":
                return store(being, "Type", ((Horse.Variant) args[0]).ordinal());
            case "Horse.getColor":
                return Horse.Color.values()[number(being, "Variant") & 255];
            case "Horse.setColor":
                return store(being, "Variant", ((Horse.Color) args[0]).ordinal() | number(being, "Variant") & 0xff00);
            case "Horse.getStyle":
                return Horse.Style.values()[number(being, "Variant") >> 8 & 255];
            case "Horse.setStyle":
                return store(being, "Variant", ((Horse.Style) args[0]).ordinal() << 8 | number(being, "Variant") & 255);
            case "Horse.getMaxDomestication":
                return 100;
            case "Painting.getArt":
                return Art.getByName(String.valueOf(being.tag().get("Motive")));
            case "Hanging.getFacing":
            case "Attachable.getAttachedFace":
                return facing(being, name.startsWith("Attachable"));
            case "Enderman.getCarriedMaterial":
                return new MaterialData(Material.getMaterial(number(being, "carried")), (byte) number(being, "carriedData"));
            case "Enderman.setCarriedMaterial":
                merge(being, "carriedData", (short) ((MaterialData) args[0]).getData());
                return store(being, "carried", (short) ((MaterialData) args[0]).getItemTypeId());
            case "FallingBlock.getMaterial":
                return Material.getMaterial(number(being, "TileID"));
            case "FallingBlock.getBlockId":
                return number(being, "TileID");
            case "FallingBlock.getBlockData":
                return (byte) number(being, "Data");
            case "FallingBlock.getDropItem":
                return true;
            default:
                return pose(being, name, args);
        }
    }

    private static BlockFace facing(Being being, boolean attached) {
        BlockFace[] faces = {BlockFace.SOUTH, BlockFace.WEST, BlockFace.NORTH, BlockFace.EAST};
        BlockFace ret = faces[number(being, "Facing") & 3];

        return attached ? ret.getOppositeFace() : ret;
    }

    private static Object pose(Being being, String name, Object[] args) {
        if(!name.startsWith("ArmorStand.") || !name.endsWith("Pose")) {
            return null;
        }

        String part = name.substring("ArmorStand.get".length(), name.length() - "Pose".length());
        Map<String, Object> poses = Nbt.map(being.tag().get("Pose"));
        if(args == null) {
            List<Number> turns = Nbt.list(poses.get(part));
            return turns.size() < 3 ? EulerAngle.ZERO : new EulerAngle(Math.toRadians(turns.get(0).doubleValue()),
                Math.toRadians(turns.get(1).doubleValue()), Math.toRadians(turns.get(2).doubleValue()));
        }

        EulerAngle angle = (EulerAngle) args[0];
        poses.put(part, Arrays.asList((float) Math.toDegrees(angle.getX()), (float) Math.toDegrees(angle.getY()),
            (float) Math.toDegrees(angle.getZ())));

        return store(being, "Pose", poses);
    }
}
