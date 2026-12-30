package org.bukkit.craftbukkit.v1_8_R3;

import gravel.Central;
import org.bukkit.command.SimpleCommandMap;
import org.bukkit.plugin.SimplePluginManager;

public final class CraftServer extends Central {
    private final SimpleCommandMap commandMap = commands;
    private final SimplePluginManager pluginManager = plugins;

    public SimpleCommandMap getCommandMap() {
        return commandMap;
    }

    @Override
    public SimplePluginManager getPluginManager() {
        return pluginManager;
    }
}
