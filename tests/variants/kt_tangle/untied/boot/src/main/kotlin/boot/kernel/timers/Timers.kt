package boot.kernel.timers

class Timers {
    private val due = mutableListOf<Pair<Int, Long>>()

    fun arm(id: Int, at: Long) {
        due.add(id to at)
    }

    fun fire(now: Long): List<Int> {
        val fired = due.filter { (_, at) -> at <= now }.map { (id, _) -> id }
        due.removeAll { (_, at) -> at <= now }
        return fired
    }
}
