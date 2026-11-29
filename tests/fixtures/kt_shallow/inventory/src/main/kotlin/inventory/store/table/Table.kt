package inventory.store.table

class Table {
    private val keys = mutableListOf<Int>()
    private val values = mutableListOf<Int>()

    fun count(): Int = keys.size

    fun put(key: Int, value: Int) {
        val at = find(key)
        if (at < 0) {
            keys.add(key)
            values.add(value)
        } else {
            values[at] = value
        }
    }

    fun find(key: Int): Int = keys.indexOf(key)

    fun value(at: Int): Int = values[at]

    fun take(at: Int): Int {
        keys.removeAt(at)
        return values.removeAt(at)
    }
}
