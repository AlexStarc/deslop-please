package inventory.store

import inventory.store.table.Table

class Store(private val table: Table = Table(), private val most: Int) {
    fun limit(): Int = most

    fun insert(key: Int, value: Int): Boolean {
        if (table.count() >= most) {
            return false
        }
        table.put(key, value)
        return true
    }

    fun get(key: Int): Int? {
        val at = table.find(key)
        return at?.let { table.value(it) }
    }

    fun remove(key: Int): Int? {
        val at = table.find(key) ?: return null
        return table.take(at)
    }

    fun contains(key: Int): Boolean = table.find(key) != null

    fun room(): Int = most - table.count()

    fun isFull(): Boolean = room() == 0

    fun total(): Long {
        var sum = 0L
        for (at in 0 until table.count()) {
            sum += table.value(at).toLong()
        }
        return sum
    }

    fun largest(): Int? {
        var best: Int? = null
        for (at in 0 until table.count()) {
            best = maxOf(best ?: 0, table.value(at))
        }
        return best
    }
}
