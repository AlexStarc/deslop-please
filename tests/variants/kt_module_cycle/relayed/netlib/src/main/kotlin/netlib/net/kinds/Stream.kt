package netlib.net.kinds

import netlib.net.limits.backlogMost

class Stream(val backlog: Int, var pending: Int = 0) {
    companion object {
        fun open(backlog: Int): Stream? = if (backlog > backlogMost()) null else Stream(backlog)
    }

    fun accept(): Boolean {
        val room = pending < backlog
        if (room) {
            pending += 1
        }
        return room
    }
}
