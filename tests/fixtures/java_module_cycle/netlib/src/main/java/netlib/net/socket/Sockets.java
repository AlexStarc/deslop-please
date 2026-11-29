package netlib.net.socket;

import netlib.net.kinds.Stream;

public final class Sockets {
    private Sockets() {}

    public static Stream listen(int backlog) {
        return Stream.open(backlog);
    }
}
