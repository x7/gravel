package gravel;

import java.util.Arrays;
import java.util.Set;
import org.bukkit.Bukkit;
import org.bukkit.Server;
import org.bukkit.block.Block;
import org.bukkit.command.BlockCommandSender;
import org.bukkit.command.CommandSender;
import org.bukkit.command.ConsoleCommandSender;
import org.bukkit.conversations.Conversation;
import org.bukkit.conversations.ConversationAbandonedEvent;
import org.bukkit.conversations.ManuallyAbandonedConversationCanceller;
import org.bukkit.permissions.PermissibleBase;
import org.bukkit.permissions.Permission;
import org.bukkit.permissions.PermissionAttachment;
import org.bukkit.permissions.PermissionAttachmentInfo;
import org.bukkit.permissions.ServerOperator;
import org.bukkit.plugin.Plugin;

public class Console implements CommandSender {
    private final PermissibleBase permissions = new PermissibleBase(new ServerOperator() {
        @Override
        public boolean isOp() {
            return true;
        }

        @Override
        public void setOp(boolean operator) {
        }
    });

    public static final class Main extends Console implements ConsoleCommandSender {
        private final Talks talks = new Talks();

        @Override
        public boolean isConversing() {
            return talks.isTalking();
        }

        @Override
        public void acceptConversationInput(String input) {
            talks.hear(input);
        }

        @Override
        public boolean beginConversation(Conversation conversation) {
            return talks.begin(conversation);
        }

        @Override
        public void abandonConversation(Conversation conversation) {
            abandonConversation(conversation, new ConversationAbandonedEvent(conversation, new ManuallyAbandonedConversationCanceller()));
        }

        @Override
        public void abandonConversation(Conversation conversation, ConversationAbandonedEvent details) {
            talks.abandon(conversation, details);
        }

        @Override
        public void sendRawMessage(String message) {
            sendMessage(message);
        }
    }

    public static final class InBlock extends Console implements BlockCommandSender {
        private final Block block;

        InBlock(Block block) {
            this.block = block;
        }

        @Override
        public Block getBlock() {
            return block;
        }

        @Override
        public String getName() {
            return "@";
        }

        @Override
        public void sendMessage(String message) {
        }
    }

    @Override
    public void sendMessage(String message) {
        Host.post("console.message", message);
    }

    @Override
    public void sendMessage(String[] messages) {
        Arrays.stream(messages).forEach(this::sendMessage);
    }

    @Override
    public Server getServer() {
        return Bukkit.getServer();
    }

    @Override
    public String getName() {
        return "CONSOLE";
    }

    @Override
    public boolean isOp() {
        return true;
    }

    @Override
    public void setOp(boolean operator) {
        throw new UnsupportedOperationException("Cannot change operator status of server console");
    }

    @Override
    public boolean isPermissionSet(String name) {
        return permissions.isPermissionSet(name);
    }

    @Override
    public boolean isPermissionSet(Permission permission) {
        return permissions.isPermissionSet(permission);
    }

    @Override
    public boolean hasPermission(String name) {
        return permissions.hasPermission(name);
    }

    @Override
    public boolean hasPermission(Permission permission) {
        return permissions.hasPermission(permission);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, String name, boolean value) {
        return permissions.addAttachment(plugin, name, value);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin) {
        return permissions.addAttachment(plugin);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, String name, boolean value, int ticks) {
        return permissions.addAttachment(plugin, name, value, ticks);
    }

    @Override
    public PermissionAttachment addAttachment(Plugin plugin, int ticks) {
        return permissions.addAttachment(plugin, ticks);
    }

    @Override
    public void removeAttachment(PermissionAttachment attachment) {
        permissions.removeAttachment(attachment);
    }

    @Override
    public void recalculatePermissions() {
        permissions.recalculatePermissions();
    }

    @Override
    public Set<PermissionAttachmentInfo> getEffectivePermissions() {
        return permissions.getEffectivePermissions();
    }
}
