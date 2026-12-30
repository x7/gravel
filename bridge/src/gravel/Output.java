package gravel;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.util.logging.Handler;
import java.util.logging.Level;
import java.util.logging.LogRecord;
import java.util.logging.Logger;
import java.util.logging.SimpleFormatter;

public final class Output extends Handler {
    static final Logger LOGGER = Logger.getLogger("Minecraft");
    private final SimpleFormatter formatter = new SimpleFormatter();

    static void start() {
        Logger root = Logger.getLogger("");
        for(Handler handler : root.getHandlers()) {
            root.removeHandler(handler);
        }

        root.addHandler(new Output());
        System.setOut(stream(Level.INFO));
        System.setErr(stream(Level.WARNING));
    }

    private static PrintStream stream(Level level) {
        ByteArrayOutputStream line = new ByteArrayOutputStream() {
            @Override
            public synchronized void flush() {
                String text = toString();
                if(!text.endsWith("\n")) {
                    return;
                }

                reset();
                LOGGER.log(level, "{0}", text.trim());
            }
        };

        return new PrintStream(line, true);
    }

    static void problem(String message, Throwable error) {
        LOGGER.log(Level.SEVERE, message, error);
    }

    private static int rank(Level level) {
        if(level.intValue() >= Level.SEVERE.intValue()) {
            return 2;
        }

        return level.intValue() >= Level.WARNING.intValue() ? 1 : 0;
    }

    @Override
    public void publish(LogRecord record) {
        if(!isLoggable(record)) {
            return;
        }

        StringWriter text = new StringWriter();
        text.append(formatter.formatMessage(record));
        if(record.getThrown() != null) {
            text.append('\n');
            record.getThrown().printStackTrace(new PrintWriter(text, true));
        }

        Host.post("log", rank(record.getLevel()), text.toString().trim());
    }

    @Override
    public void flush() {
    }

    @Override
    public void close() {
    }
}
