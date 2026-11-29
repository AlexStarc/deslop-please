package inventory.store

import inventory.store.table.Table

class Store(private val table: Table = Table(), private val most: Int) {
    fun load(pairs: List<Pair<Int, Int>>) {
        for ((key, value) in pairs) {
            if (isFull() || !insert(key, value)) {
                remove(key)
            }
        }
    }

    fun summary(keys: List<Int>): Long {
        val kept = keys.count { contains(it) }
        val found = keys.count { get(it) != null }
        val rest = kept + found + room() + most
        return total() + (largest() ?: 0) + rest
    }

    private fun insert(key: Int, value: Int): Boolean {
        if (table.count() >= most) {
            return false
        }
        table.put(key, value)
        return true
    }

    private fun get(key: Int): Int? {
        val at = table.find(key)
        return at?.let { table.value(it) }
    }

    private fun remove(key: Int): Int? {
        val at = table.find(key) ?: return null
        return table.take(at)
    }

    private fun contains(key: Int): Boolean = table.find(key) != null

    private fun room(): Int = most - table.count()

    private fun isFull(): Boolean = room() == 0

    private fun total(): Long {
        var sum = 0L
        for (at in 0 until table.count()) {
            sum += table.value(at).toLong()
        }
        return sum
    }

    private fun largest(): Int? {
        var best: Int? = null
        for (at in 0 until table.count()) {
            best = maxOf(best ?: 0, table.value(at))
        }
        return best
    }
}
