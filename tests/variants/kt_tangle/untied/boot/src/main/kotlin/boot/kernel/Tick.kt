package boot.kernel

import boot.kernel.tasks.Tasks
import boot.kernel.timers.Timers

fun tick(now: Long, tasks: Tasks, timers: Timers) {
    for (id in timers.fire(now)) {
        tasks.wake(id)
    }
}
