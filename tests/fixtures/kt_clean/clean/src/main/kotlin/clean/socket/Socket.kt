package clean.socket

import clean.kinds.Ready
import clean.socket.datagram.send

fun sendNow(): Ready = send()
