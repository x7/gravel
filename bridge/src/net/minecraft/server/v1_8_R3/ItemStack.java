package net.minecraft.server.v1_8_R3;

public final class ItemStack {
    private NBTTagCompound tag;

    public NBTTagCompound getTag() {
        return tag;
    }

    public void setTag(NBTTagCompound tag) {
        this.tag = tag;
    }

    public boolean hasTag() {
        return tag != null;
    }
}
