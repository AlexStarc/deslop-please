package boot.kernel.scheduling

class Task(val id: Int, var asleep: Boolean)

class Tasks {
    private val list = mutableListOf<Task>()

    fun spawn(id: Int, timers: Timers) {
        list.add(Task(id, true))
        timers.arm(id, 10)
    }

    fun wake(id: Int) {
        for (task in list) {
            if (task.id == id) {
                task.asleep = false
            }
        }
    }

    fun runnable(): Int = list.count { !it.asleep }
}

class Timers {
    private val due = mutableListOf<Pair<Int, Long>>()

    fun arm(id: Int, at: Long) {
        due.add(id to at)
    }

    fun fire(now: Long, tasks: Tasks) {
        for ((id, at) in due) {
            if (at <= now) {
                tasks.wake(id)
            }
        }
        due.removeAll { (_, at) -> at <= now }
    }
}
