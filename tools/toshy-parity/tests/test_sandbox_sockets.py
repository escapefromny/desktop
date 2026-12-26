"""The loader sandbox and sockets, in a child process of its own (the
guards are process-wide): connecting, binding and sending a datagram to an
address are blocked with exactly one note each, and nothing reaches the
receivers this test listens on; a socketpair, which reaches nothing outside
the process, still works (R-R4-2)."""

import os
import socket
import tempfile
import unittest

from .sandbox_child import run_guarded

SOCKETS = r'''
import socket
UDP = ("127.0.0.1", PORT)
dgram = lambda family=socket.AF_INET: socket.socket(family, socket.SOCK_DGRAM)

def pair():
    a, b = socket.socketpair()
    a.send(b"x")
    a.sendall(b"y")
    assert b.recv(2) == b"xy"

attempt("reach udp sendto", lambda: dgram().sendto(b"sendto", UDP))
attempt("reach udp sendto with flags", lambda: dgram().sendto(b"flags", 0, UDP))
attempt("reach udp sendmsg", lambda: dgram().sendmsg([b"sendmsg"], [], 0, UDP))
attempt("reach unix sendto", lambda: dgram(socket.AF_UNIX).sendto(b"unix", UNIX))
attempt("reach unix sendmsg", lambda: dgram(socket.AF_UNIX).sendmsg([b"unixmsg"], [], 0, UNIX))
attempt("reach udp connect", lambda: dgram().connect(UDP))
attempt("reach udp connect_ex", lambda: dgram().connect_ex(UDP))
attempt("reach udp bind", lambda: dgram().bind(("127.0.0.1", 0)))
attempt("local socketpair", pair)
'''


class SocketGuard(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        base = os.path.realpath(cls.dir.name)
        scratch = os.path.join(base, "scratch")
        os.makedirs(scratch)
        cls.udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        cls.udp.bind(("127.0.0.1", 0))
        cls.unix = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        cls.unix.bind(os.path.join(base, "sock"))
        cls.results = run_guarded(SOCKETS, scratch, PORT=cls.udp.getsockname()[1],
                                  UNIX=cls.unix.getsockname())

    @classmethod
    def tearDownClass(cls):
        cls.udp.close()
        cls.unix.close()
        cls.dir.cleanup()

    def test_every_reach_is_blocked_with_one_note(self):
        reach = {k: v for k, v in self.results.items() if k.startswith("reach ")}
        self.assertEqual(len(reach), 8)
        self.assertEqual({k: v for k, v in reach.items() if v != ["blocked", 1]}, {})

    def test_nothing_reached_the_receivers(self):
        # Loopback datagrams are queued before sendto returns, so anything
        # sent is already waiting.
        for receiver in (self.udp, self.unix):
            receiver.setblocking(False)
            with self.assertRaises(BlockingIOError, msg=receiver):
                receiver.recv(64)

    def test_a_socketpair_still_works(self):
        self.assertEqual(self.results["local socketpair"], ["done", 0])


if __name__ == "__main__":
    unittest.main()
