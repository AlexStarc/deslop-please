package inventory.app

import inventory.store.Store
import inventory.store.contains
import inventory.store.get
import inventory.store.insert
import inventory.store.isFull
import inventory.store.largest
import inventory.store.limit
import inventory.store.remove
import inventory.store.room
import inventory.store.total

fun run(pairs: List<Pair<Int, Int>>): Long {
    val store = Store(most = 8)
    for ((key, value) in pairs) {
        if (isFull(store) || !insert(store, key, value)) {
            remove(store, key)
        }
    }
    val kept = pairs.count { (key, _) -> contains(store, key) }
    val found = pairs.count { (key, _) -> get(store, key) != null }
    val rest = kept + found + room(store) + limit(store)
    return total(store) + (largest(store) ?: 0) + rest
}
