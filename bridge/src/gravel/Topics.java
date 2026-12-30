package gravel;

import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import org.bukkit.command.Command;
import org.bukkit.help.GenericCommandHelpTopic;
import org.bukkit.help.HelpMap;
import org.bukkit.help.HelpTopic;
import org.bukkit.help.HelpTopicFactory;

public final class Topics implements HelpMap {
    private final Map<String, HelpTopic> topics = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
    private final Map<Class<?>, HelpTopicFactory<?>> factories = new HashMap<>();

    void fill(Collection<Command> commands) {
        commands.stream().filter(command -> !topics.containsKey("/" + command.getLabel())).forEach(command -> addTopic(topicOf(command)));
    }

    @SuppressWarnings({"unchecked", "rawtypes"})
    private HelpTopic topicOf(Command command) {
        for(Map.Entry<Class<?>, HelpTopicFactory<?>> entry : factories.entrySet()) {
            if(entry.getKey().isInstance(command)) {
                return ((HelpTopicFactory) entry.getValue()).createTopic(command);
            }
        }

        return new GenericCommandHelpTopic(command);
    }

    @Override
    public HelpTopic getHelpTopic(String name) {
        return topics.get(name);
    }

    @Override
    public Collection<HelpTopic> getHelpTopics() {
        return topics.values();
    }

    @Override
    public void addTopic(HelpTopic topic) {
        if(topic != null) {
            topics.putIfAbsent(topic.getName(), topic);
        }
    }

    @Override
    public void clear() {
        topics.clear();
    }

    @Override
    public void registerHelpTopicFactory(Class<?> kind, HelpTopicFactory<?> factory) {
        factories.put(kind, factory);
    }

    @Override
    public List<String> getIgnoredPlugins() {
        return new ArrayList<>();
    }
}
