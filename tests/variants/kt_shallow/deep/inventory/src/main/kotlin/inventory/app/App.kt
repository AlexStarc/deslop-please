package inventory.app

import inventory.store.Store

fun run(pairs: List<Pair<Int, Int>>): Long {
    val store = Store(most = 8)
    store.load(pairs)
    return store.summary(pairs.map { (key, _) -> key })
}
