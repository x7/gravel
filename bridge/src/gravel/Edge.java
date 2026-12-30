package gravel;

import java.util.List;
import org.bukkit.Location;
import org.bukkit.WorldBorder;

public final class Edge implements WorldBorder {
    private static final double WIDEST = 6.0E7;
    private final Realm world;

    Edge(Realm world) {
        this.world = world;
    }

    private double get(String key) {
        return Host.decimal("border.get", key);
    }

    private void set(String key, double value) {
        Host.post("border.set", key, value);
    }

    @Override
    public void reset() {
        setSize(WIDEST);
        setDamageAmount(0.2);
        setDamageBuffer(5);
        setWarningDistance(5);
        setWarningTime(15);
        setCenter(0, 0);
    }

    @Override
    public double getSize() {
        return get("size");
    }

    @Override
    public void setSize(double size) {
        setSize(size, 0);
    }

    @Override
    public void setSize(double size, long seconds) {
        Host.post("border.grow", Math.min(WIDEST, Math.max(1, size)), seconds);
    }

    @Override
    public Location getCenter() {
        List<Double> center = Host.call("border.get", "center");

        return new Location(world, center.get(0), 0, center.get(1));
    }

    @Override
    public void setCenter(double x, double z) {
        Host.post("border.center", x, z);
    }

    @Override
    public void setCenter(Location spot) {
        setCenter(spot.getX(), spot.getZ());
    }

    @Override
    public double getDamageBuffer() {
        return get("buffer");
    }

    @Override
    public void setDamageBuffer(double blocks) {
        set("buffer", blocks);
    }

    @Override
    public double getDamageAmount() {
        return get("damage");
    }

    @Override
    public void setDamageAmount(double damage) {
        set("damage", damage);
    }

    @Override
    public int getWarningTime() {
        return (int) get("warning_time");
    }

    @Override
    public void setWarningTime(int seconds) {
        set("warning_time", seconds);
    }

    @Override
    public int getWarningDistance() {
        return (int) get("warning_distance");
    }

    @Override
    public void setWarningDistance(int distance) {
        set("warning_distance", distance);
    }
}
