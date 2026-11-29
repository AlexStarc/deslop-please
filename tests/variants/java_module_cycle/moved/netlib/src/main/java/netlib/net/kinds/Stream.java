package netlib.net.kinds;

public final class Stream {
    private static final int BACKLOG_MOST = 16;

    private final int backlog;
    private int pending;

    private Stream(int backlog) {
        this.backlog = backlog;
        this.pending = 0;
    }

    public static Stream open(int backlog) {
        return backlog > BACKLOG_MOST ? null : new Stream(backlog);
    }

    public boolean accept() {
        boolean room = pending < backlog;
        if (room) {
            pending += 1;
        }
        return room;
    }
}
