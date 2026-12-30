package org.bukkit.craftbukkit.v1_8_R3.inventory;

import net.minecraft.server.v1_8_R3.ItemStack;

public final class CraftItemStack extends org.bukkit.inventory.ItemStack {
    final ItemStack handle = new ItemStack();

    public CraftItemStack(org.bukkit.inventory.ItemStack stack) {
        super(stack);
    }
}
