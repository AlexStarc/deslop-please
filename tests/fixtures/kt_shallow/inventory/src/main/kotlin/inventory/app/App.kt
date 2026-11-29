package inventory.app

import inventory.store.Store

fun run(pairs: List<Pair<Int, Int>>): Long {
    val store = Store(most = 8)
    for ((key, value) in pairs) {
        if (store.isFull() || !store.insert(key, value)) {
            store.remove(key)
        }
    }
    val kept = pairs.count { (key, _) -> store.contains(key) }
    val found = pairs.count { (key, _) -> store.get(key) != null }
    val rest = kept + found + store.room() + store.limit()
    return store.total() + (store.largest() ?: 0) + rest
}
