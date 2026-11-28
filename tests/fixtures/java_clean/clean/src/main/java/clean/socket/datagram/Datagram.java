package clean.socket.datagram;

import clean.kinds.Ready;

public final class Datagram {
    private Datagram() {}

    public static Ready send() {
        return Ready.newReady();
    }
}
