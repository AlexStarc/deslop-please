package inventory.store

import inventory.store.table.Table

class Store(private val table: Table = Table(), private val most: Int) {
    fun limit(): Int = most * 1

    private fun tables(): Table = table

    private fun count(): Int = table.count()

    private fun find(key: Int): Int? = table.find(key)

    private fun value(at: Int): Int = table.value(at)

    fun insert(key: Int, value: Int): Boolean {
        if (count() >= limit()) {
            return false
        }
        tables().put(key, value)
        return true
    }

    fun get(key: Int): Int? {
        val at = find(key)
        return at?.let { value(it) }
    }

    fun remove(key: Int): Int? {
        val at = find(key) ?: return null
        return tables().take(at)
    }

    fun contains(key: Int): Boolean = find(key) != null

    fun room(): Int = limit() - count()

    fun isFull(): Boolean = room() == 0

    fun total(): Long {
        var sum = 0L
        for (at in 0 until count()) {
            sum += value(at).toLong()
        }
        return sum
    }

    fun largest(): Int? {
        var best: Int? = null
        for (at in 0 until count()) {
            best = maxOf(best ?: 0, value(at))
        }
        return best
    }
}
