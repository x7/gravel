package net.minecraft.server.v1_8_R3;

import java.util.HashMap;
import java.util.Map;

public class NBTTagCompound extends NBTBase {
    private final Map<String, Object> values = new HashMap<>();

    public NBTTagCompound getCompound(String key) {
        Object found = values.get(key);

        return found instanceof NBTTagCompound ? (NBTTagCompound) found : new NBTTagCompound();
    }

    public void set(String key, NBTBase value) {
        values.put(key, value);
    }

    public void setString(String key, String value) {
        values.put(key, value);
    }

    public String getString(String key) {
        Object found = values.get(key);

        return found instanceof String ? (String) found : "";
    }

    public void remove(String key) {
        values.remove(key);
    }

    public boolean hasKey(String key) {
        return values.containsKey(key);
    }
}
