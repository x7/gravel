package gravel;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Callable;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Collectors;
import org.apache.commons.lang.Validate;
import org.bukkit.plugin.IllegalPluginAccessException;
import org.bukkit.plugin.Plugin;
import org.bukkit.scheduler.BukkitRunnable;
import org.bukkit.scheduler.BukkitScheduler;
import org.bukkit.scheduler.BukkitTask;
import org.bukkit.scheduler.BukkitWorker;

public final class Tasks implements BukkitScheduler {
    static final Tasks SCHEDULER = new Tasks();
    private final Map<Integer, Task> tasks = new ConcurrentHashMap<>();
    private final AtomicInteger counter = new AtomicInteger();
    private final ExecutorService pool = Executors.newCachedThreadPool(job -> {
        Thread ret = new Thread(job, "Plugin worker");
        ret.setDaemon(true);

        return ret;
    });
    private volatile long tick;

    public final class Task implements BukkitTask, BukkitWorker, Runnable {
        final int id = counter.incrementAndGet();
        final Plugin owner;
        final Runnable job;
        final boolean async;
        final long period;
        volatile long next;
        volatile Thread worker;
        volatile boolean cancelled;

        Task(Plugin owner, Runnable job, boolean async, long delay, long period) {
            this.owner = owner;
            this.job = job;
            this.async = async;
            this.period = period;
            next = tick + Math.max(delay, 1);
        }

        @Override
        public int getTaskId() {
            return id;
        }

        @Override
        public Plugin getOwner() {
            return owner;
        }

        @Override
        public Thread getThread() {
            return worker;
        }

        @Override
        public boolean isSync() {
            return !async;
        }

        @Override
        public void cancel() {
            cancelTask(id);
        }

        @Override
        public void run() {
            worker = Thread.currentThread();
            try {
                job.run();
            }
            catch(Throwable error) {
                Output.problem("Task #" + id + " of " + owner.getName() + " caused a problem", error);
            }

            worker = null;
            if(period <= 0 || cancelled) {
                tasks.remove(id, this);
            }
        }

        void start() {
            next = period > 0 ? tick + period : Long.MAX_VALUE;
            if(async) {
                pool.execute(this);
                return;
            }

            run();
        }
    }

    void tick() {
        tick++;
        List<Task> due = tasks.values().stream().filter(task -> task.next <= tick).collect(Collectors.toList());
        due.sort((first, second) -> first.next == second.next ? first.id - second.id : Long.compare(first.next, second.next));
        for(Task task : due) {
            if(!task.cancelled) {
                task.start();
            }
        }
    }

    void close() {
        cancelAllTasks();
        pool.shutdown();
        try {
            pool.awaitTermination(3, TimeUnit.SECONDS);
        }
        catch(InterruptedException error) {
            Thread.currentThread().interrupt();
        }
    }

    void inBackground(Runnable job) {
        pool.execute(job);
    }

    private Task add(Plugin plugin, Runnable job, boolean async, long delay, long period) {
        Validate.notNull(plugin, "Plugin cannot be null");
        Validate.notNull(job, "Task cannot be null");
        if(!plugin.isEnabled()) {
            throw new IllegalPluginAccessException("Plugin attempted to register task while disabled");
        }

        Task ret = new Task(plugin, job, async, delay, period);
        tasks.put(ret.id, ret);

        return ret;
    }

    @Override
    public int scheduleSyncDelayedTask(Plugin plugin, Runnable job, long delay) {
        return add(plugin, job, false, delay, 0).id;
    }

    @Override
    public int scheduleSyncDelayedTask(Plugin plugin, BukkitRunnable job, long delay) {
        return job.runTaskLater(plugin, delay).getTaskId();
    }

    @Override
    public int scheduleSyncDelayedTask(Plugin plugin, Runnable job) {
        return scheduleSyncDelayedTask(plugin, job, 0);
    }

    @Override
    public int scheduleSyncDelayedTask(Plugin plugin, BukkitRunnable job) {
        return scheduleSyncDelayedTask(plugin, job, 0);
    }

    @Override
    public int scheduleSyncRepeatingTask(Plugin plugin, Runnable job, long delay, long period) {
        return add(plugin, job, false, delay, Math.max(period, 1)).id;
    }

    @Override
    public int scheduleSyncRepeatingTask(Plugin plugin, BukkitRunnable job, long delay, long period) {
        return job.runTaskTimer(plugin, delay, period).getTaskId();
    }

    @Override
    public int scheduleAsyncDelayedTask(Plugin plugin, Runnable job, long delay) {
        return add(plugin, job, true, delay, 0).id;
    }

    @Override
    public int scheduleAsyncDelayedTask(Plugin plugin, Runnable job) {
        return scheduleAsyncDelayedTask(plugin, job, 0);
    }

    @Override
    public int scheduleAsyncRepeatingTask(Plugin plugin, Runnable job, long delay, long period) {
        return add(plugin, job, true, delay, Math.max(period, 1)).id;
    }

    @Override
    public <T> Future<T> callSyncMethod(Plugin plugin, Callable<T> job) {
        FutureTask<T> ret = new FutureTask<>(job);
        add(plugin, ret, false, 0, 0);

        return ret;
    }

    @Override
    public void cancelTask(int id) {
        Task task = tasks.remove(id);
        if(task != null) {
            task.cancelled = true;
        }
    }

    @Override
    public void cancelTasks(Plugin plugin) {
        tasks.values().stream().filter(task -> task.owner.equals(plugin)).forEach(Task::cancel);
    }

    @Override
    public void cancelAllTasks() {
        new ArrayList<>(tasks.values()).forEach(Task::cancel);
    }

    @Override
    public boolean isCurrentlyRunning(int id) {
        Task task = tasks.get(id);

        return task != null && task.worker != null;
    }

    @Override
    public boolean isQueued(int id) {
        Task task = tasks.get(id);

        return task != null && task.next != Long.MAX_VALUE;
    }

    @Override
    public List<BukkitWorker> getActiveWorkers() {
        return tasks.values().stream().filter(task -> task.async && task.worker != null).collect(Collectors.toList());
    }

    @Override
    public List<BukkitTask> getPendingTasks() {
        return new ArrayList<>(tasks.values());
    }

    @Override
    public BukkitTask runTask(Plugin plugin, Runnable job) {
        return add(plugin, job, false, 0, 0);
    }

    @Override
    public BukkitTask runTask(Plugin plugin, BukkitRunnable job) {
        return job.runTask(plugin);
    }

    @Override
    public BukkitTask runTaskAsynchronously(Plugin plugin, Runnable job) {
        return add(plugin, job, true, 0, 0);
    }

    @Override
    public BukkitTask runTaskAsynchronously(Plugin plugin, BukkitRunnable job) {
        return job.runTaskAsynchronously(plugin);
    }

    @Override
    public BukkitTask runTaskLater(Plugin plugin, Runnable job, long delay) {
        return add(plugin, job, false, delay, 0);
    }

    @Override
    public BukkitTask runTaskLater(Plugin plugin, BukkitRunnable job, long delay) {
        return job.runTaskLater(plugin, delay);
    }

    @Override
    public BukkitTask runTaskLaterAsynchronously(Plugin plugin, Runnable job, long delay) {
        return add(plugin, job, true, delay, 0);
    }

    @Override
    public BukkitTask runTaskLaterAsynchronously(Plugin plugin, BukkitRunnable job, long delay) {
        return job.runTaskLaterAsynchronously(plugin, delay);
    }

    @Override
    public BukkitTask runTaskTimer(Plugin plugin, Runnable job, long delay, long period) {
        return add(plugin, job, false, delay, Math.max(period, 1));
    }

    @Override
    public BukkitTask runTaskTimer(Plugin plugin, BukkitRunnable job, long delay, long period) {
        return job.runTaskTimer(plugin, delay, period);
    }

    @Override
    public BukkitTask runTaskTimerAsynchronously(Plugin plugin, Runnable job, long delay, long period) {
        return add(plugin, job, true, delay, Math.max(period, 1));
    }

    @Override
    public BukkitTask runTaskTimerAsynchronously(Plugin plugin, BukkitRunnable job, long delay, long period) {
        return job.runTaskTimerAsynchronously(plugin, delay, period);
    }
}
