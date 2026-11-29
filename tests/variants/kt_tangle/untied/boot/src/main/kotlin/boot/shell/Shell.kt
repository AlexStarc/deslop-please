package boot.shell

import boot.kernel.tick
import boot.kernel.tasks.Tasks
import boot.kernel.timers.Timers

fun banner(width: Int): String = "-".repeat(width)

fun prompt(name: String): String = "$name> "

fun boot(ids: List<Int>, until: Long): Int {
    val tasks = Tasks()
    val timers = Timers()
    for (id in ids) {
        tasks.spawn(id)
    }
    var awake = 0
    for (now in 0 until until) {
        tick(now, tasks, timers)
        awake = tasks.runnable()
    }
    return awake
}
