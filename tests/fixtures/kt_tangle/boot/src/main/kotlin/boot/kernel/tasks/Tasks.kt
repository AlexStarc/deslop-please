package boot.kernel.tasks

import boot.kernel.timers.Timers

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
