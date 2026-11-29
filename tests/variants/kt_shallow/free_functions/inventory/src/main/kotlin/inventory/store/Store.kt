package inventory.store

import inventory.store.table.Table

class Store(val table: Table = Table(), val most: Int)

fun limit(store: Store): Int = store.most * 1

fun insert(store: Store, key: Int, value: Int): Boolean {
    if (store.table.count() >= store.most) {
        return false
    }
    store.table.put(key, value)
    return true
}

fun get(store: Store, key: Int): Int? {
    val at = store.table.find(key)
    return at?.let { store.table.value(it) }
}

fun remove(store: Store, key: Int): Int? {
    val at = store.table.find(key) ?: return null
    return store.table.take(at)
}

fun contains(store: Store, key: Int): Boolean = store.table.find(key) != null

fun room(store: Store): Int = store.most - store.table.count()

fun isFull(store: Store): Boolean = room(store) == 0

fun total(store: Store): Long {
    var sum = 0L
    for (at in 0 until store.table.count()) {
        sum += store.table.value(at).toLong()
    }
    return sum
}

fun largest(store: Store): Int? {
    var best: Int? = null
    for (at in 0 until store.table.count()) {
        best = maxOf(best ?: 0, store.table.value(at))
    }
    return best
}
