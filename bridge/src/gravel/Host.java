package gravel;

import java.util.concurrent.BlockingQueue;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public final class Host {
    private static final BlockingQueue<Runnable> WAITING = new LinkedBlockingQueue<>();
    private static volatile Thread game;
    private static volatile boolean closed;

    private Host() {
    }

    private static native byte[] send(byte[] request);

    public static byte[] receive(byte[] data) {
        game = Thread.currentThread();
        Object ret = null;
        try {
            Object[] values = Nbt.unpack(data);
            ret = Doorway.answer((String) values[0], new Args(values));
        }
        catch(Throwable error) {
            Output.problem("A plugin caused a problem", error);
        }

        return Nbt.pack(ret);
    }

    static boolean isGameThread() {
        return Thread.currentThread() == game;
    }

    static void close() {
        closed = true;
        runWaiting();
    }

    static void runWaiting() {
        for(Runnable task = WAITING.poll(); task != null; task = WAITING.poll()) {
            task.run();
        }
    }

    static void rest(long nanos) {
        long end = System.nanoTime() + nanos;
        try {
            for(long left = nanos; left > 0; left = end - System.nanoTime()) {
                Runnable task = WAITING.poll(left, TimeUnit.NANOSECONDS);
                if(task != null) {
                    task.run();
                }
            }
        }
        catch(InterruptedException stopped) {
            Thread.currentThread().interrupt();
        }
    }

    static void later(Runnable task) {
        WAITING.add(task);
    }

    private static Object ask(String name, Object[] args) {
        Object[] values = new Object[args.length + 1];
        values[0] = name;
        System.arraycopy(args, 0, values, 1, args.length);

        return Nbt.unpack(send(Nbt.pack(values)))[0];
    }

    @SuppressWarnings("unchecked")
    static <T> T call(String name, Object... args) {
        if(isGameThread()) {
            return (T) ask(name, args);
        }

        FutureTask<Object> task = new FutureTask<>(() -> ask(name, args));
        WAITING.add(task);
        while(!closed) {
            try {
                return (T) task.get(1, TimeUnit.SECONDS);
            }
            catch(TimeoutException slow) {
                continue;
            }
            catch(InterruptedException | ExecutionException error) {
                throw new IllegalStateException(error);
            }
        }

        throw new IllegalStateException("The server has stopped");
    }

    static void post(String name, Object... args) {
        if(isGameThread()) {
            ask(name, args);
            return;
        }

        WAITING.add(() -> ask(name, args));
    }

    static int number(String name, Object... args) {
        return Nbt.number(call(name, args), 0);
    }

    static boolean flag(String name, Object... args) {
        return Nbt.flag(call(name, args));
    }

    static double decimal(String name, Object... args) {
        Object ret = call(name, args);

        return ret instanceof Number ? ((Number) ret).doubleValue() : 0;
    }
}
