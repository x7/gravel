package net.minecraft.server.v1_8_R3;

public final class MinecraftServer {
    private static final MinecraftServer SERVER = new MinecraftServer();

    private MinecraftServer() {
    }

    public static MinecraftServer getServer() {
        return SERVER;
    }

    public boolean isRunning() {
        return true;
    }
}
