package netlib.net.kinds

const val BACKLOG_MOST = 16

class Stream(val backlog: Int, var pending: Int = 0) {
    companion object {
        fun open(backlog: Int): Stream? = if (backlog > BACKLOG_MOST) null else Stream(backlog)
    }

    fun accept(): Boolean {
        val room = pending < backlog
        if (room) {
            pending += 1
        }
        return room
    }
}
