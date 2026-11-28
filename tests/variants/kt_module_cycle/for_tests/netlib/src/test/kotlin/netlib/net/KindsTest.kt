package netlib.net

import netlib.net.kinds.Stream
import netlib.net.socket.listen

fun stream(): Stream = listen(1) ?: error("closed")
