package netlib.net.socket

import netlib.net.kinds.Stream

const val BACKLOG_MOST = 16

fun listen(backlog: Int): Stream? = Stream.open(backlog)
