package netlib.net.limits;

import static netlib.net.socket.SocketLimits.BACKLOG_MOST;

public final class Backlog {
    private Backlog() {}

    public static int backlogMost() {
        return BACKLOG_MOST;
    }
}
