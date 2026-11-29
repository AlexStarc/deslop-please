package netlib.net.socket

import netlib.net.kinds.Stream

fun listen(backlog: Int): Stream? = Stream.open(backlog)
