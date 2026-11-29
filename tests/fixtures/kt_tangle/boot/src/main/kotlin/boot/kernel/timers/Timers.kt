package boot.kernel.timers

import boot.kernel.tasks.Tasks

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
