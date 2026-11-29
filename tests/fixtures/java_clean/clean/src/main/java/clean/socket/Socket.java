package clean.socket;

import clean.kinds.Ready;
import clean.socket.datagram.Datagram;

public final class Socket {
    private Socket() {}

    public static Ready sendNow() {
        return Datagram.send();
    }
}
