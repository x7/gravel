package gravel;

import java.util.LinkedList;
import org.bukkit.conversations.Conversation;
import org.bukkit.conversations.ConversationAbandonedEvent;
import org.bukkit.conversations.ManuallyAbandonedConversationCanceller;

final class Talks {
    private final LinkedList<Conversation> queue = new LinkedList<>();

    synchronized boolean isTalking() {
        return !queue.isEmpty();
    }

    synchronized boolean isQuiet() {
        return isTalking() && queue.getFirst().isModal();
    }

    synchronized boolean begin(Conversation conversation) {
        if(queue.contains(conversation)) {
            return false;
        }

        queue.addLast(conversation);
        if(queue.getFirst() == conversation) {
            conversation.begin();
        }

        return true;
    }

    synchronized void hear(String input) {
        if(isTalking()) {
            queue.getFirst().acceptInput(input);
        }
    }

    synchronized void abandon(Conversation conversation, ConversationAbandonedEvent details) {
        if(!isTalking()) {
            return;
        }

        boolean current = queue.getFirst() == conversation;
        if(!queue.remove(conversation) || !current) {
            return;
        }

        conversation.abandon(details);
        if(isTalking()) {
            queue.getFirst().begin();
        }
    }

    synchronized void end() {
        for(Conversation conversation : new LinkedList<>(queue)) {
            queue.remove(conversation);
            conversation.abandon(new ConversationAbandonedEvent(conversation, new ManuallyAbandonedConversationCanceller()));
        }
    }
}
