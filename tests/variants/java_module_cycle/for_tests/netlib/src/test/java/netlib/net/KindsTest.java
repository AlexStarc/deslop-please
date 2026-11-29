package netlib.net;

import netlib.net.kinds.Stream;
import netlib.net.socket.Sockets;

public final class KindsTest {
    public static Stream stream() {
        return Sockets.listen(1);
    }
}
