package boot.shell

import boot.kernel.tasks.Tasks
import boot.kernel.timers.Timers

fun banner(width: Int): String = "-".repeat(width)

fun prompt(name: String): String = "$name> "

fun boot(ids: List<Int>, until: Long): Int {
    val tasks = Tasks()
    val timers = Timers()
    for (id in ids) {
        tasks.spawn(id, timers)
    }
    var awake = 0
    for (now in 0 until until) {
        timers.fire(now, tasks)
        awake = tasks.runnable()
    }
    return awake
}
