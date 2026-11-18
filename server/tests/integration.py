import select
import socket
import struct
import subprocess
import sys
import tempfile
import time
import unittest
from contextlib import ExitStack, contextmanager
from pathlib import Path


HEADER = struct.Struct(">IB")
WELCOME = struct.Struct(">HI16sHH")
PLAYER = struct.Struct(">Iiiihh")
WORLD_SIZE = 64 * 32 * 64


def frame(kind, body=b""):
    return HEADER.pack(len(body), kind) + body


def text(value):
    data = value.encode("utf-8")
    return struct.pack(">H", len(data)) + data


def read_exact(connection, length):
    data = bytearray()
    while len(data) < length:
        chunk = connection.recv(length - len(data))
        if not chunk:
            raise EOFError("TCP stream closed before the end of the frame")
        data.extend(chunk)
    return bytes(data)


def read_frame(connection):
    length, kind = HEADER.unpack(read_exact(connection, HEADER.size))
    return kind, read_exact(connection, length)


def until_message(connection, expected_kind, accept=lambda _: True):
    finish = time.monotonic() + 3
    while time.monotonic() < finish:
        kind, payload = read_frame(connection)
        if kind == 0x7F and expected_kind != kind:
            raise AssertionError(f"Server returned {payload!r}")
        if kind == expected_kind and accept(payload):
            return payload
    raise AssertionError(f"Server did not send message 0x{expected_kind:02x}")


def player_state(payload):
    tick, ack, count = struct.unpack_from(">IIH", payload)
    players = list(PLAYER.iter_unpack(payload[10:]))
    if len(players) != count:
        raise AssertionError(f"Invalid player count: {payload!r}")
    return tick, ack, players


def coordinates(player_tuple):
    return player_tuple[1:4]


def edit(request, action, target, block, yaw=0, pitch=0):
    return frame(6, struct.pack(">IBhhhBhh", request, action, *target, block, yaw, pitch))


def block_offset(x, y, z):
    return 8 + ((y + 8) * 64 + (z + 32)) * 64 + (x + 32)


@contextmanager
def launch_server(binary, *options):
    command = [binary, "--tcp-port", "0", "--udp-port", "0", *options]
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    try:
        readable, _, _ = select.select([process.stdout], [], [], 3)
        if not readable:
            raise AssertionError("Server startup timed out")

        words = process.stdout.readline().split()
        if words[:3] != ["Voxst", "listening", "on"]:
            process.wait(timeout=2)
            raise AssertionError(f"Server failed to start: {process.stderr.read().strip()}")
        yield ("127.0.0.1", int(words[5])), int(words[7])
    finally:
        if process.poll() is None:
            process.terminate()
        try:
            _, errors = process.communicate(timeout=3)
        except subprocess.TimeoutExpired:
            process.kill()
            process.communicate()
            raise
        if process.returncode:
            raise AssertionError(f"Server exited with {process.returncode}: {errors.strip()}")


class PeerTests(unittest.TestCase):
    def setUp(self):
        self.resources = ExitStack()
        self.addCleanup(self.resources.close)

    def connect(self):
        connection = socket.create_connection(self.address, timeout=3)
        self.addCleanup(connection.close)
        return connection

    def join(self, name, split=False):
        connection = self.connect()
        hello = frame(1, struct.pack(">H", 1) + text(name))
        if split:
            for part in [hello[:2], hello[2:5], hello[5:7], hello[7:]]:
                connection.sendall(part)
                time.sleep(0.015)
        else:
            connection.sendall(hello)

        kind, data = read_frame(connection)
        self.assertEqual(kind, 2)
        version, player_id, token, tick_hz, udp_port = WELCOME.unpack(data)
        self.assertEqual((version, tick_hz, udp_port), (1, 20, self.udp_port))

        kind, world = read_frame(connection)
        self.assertEqual((kind, len(world)), (3, 8 + WORLD_SIZE))
        kind, state = read_frame(connection)
        self.assertEqual(kind, 4)
        self.assertIn(player_id, [row[0] for row in player_state(state)[2]])
        return connection, player_id, token, world

class ServerTests(PeerTests):
    def setUp(self):
        super().setUp()
        self.address, self.udp_port = self.resources.enter_context(launch_server(BINARY))

    def test_fragmented_join_and_multiple_chat_frames(self):
        alice, alice_id, _, world = self.join("甲", split=True)
        bob, bob_id, _, _ = self.join("乙")
        self.assertNotEqual(alice_id, bob_id)
        self.assertEqual(world[block_offset(0, 3, 0)], 3)

        alice.sendall(frame(9, text("你好")) + frame(9, text("Voxst")))
        for connection in (alice, bob):
            for message in ("你好", "Voxst"):
                data = until_message(connection, 0x0A)
                self.assertEqual(data, struct.pack(">I", alice_id) + text("甲") + text(message))

    def test_edits_are_authoritative_and_rejoin_gets_latest_world(self):
        alice, _, _, _ = self.join("Alice")
        bob, _, _, _ = self.join("Bob")
        target = (0, 3, 1)
        alice.sendall(edit(1, 1, target, 1))
        expected_delta = struct.pack(">QhhhB", 1, *target, 1)
        self.assertEqual(until_message(alice, 8), expected_delta)
        self.assertEqual(until_message(bob, 8), expected_delta)
        self.assertEqual(struct.unpack(">IBQ", until_message(alice, 7)), (1, 0, 1))

        bob.sendall(edit(1, 1, target, 2, yaw=1131))
        self.assertEqual(struct.unpack(">IBQ", until_message(bob, 7)), (1, 3, 1))
        _, _, _, snapshot = self.join("Carol")
        self.assertEqual(struct.unpack_from(">Q", snapshot)[0], 1)
        self.assertEqual(snapshot[block_offset(*target)], 1)

        alice.sendall(edit(2, 2, target, 0))
        self.assertEqual(until_message(bob, 8), struct.pack(">QhhhB", 2, *target, 0))
        self.assertEqual(struct.unpack(">IBQ", until_message(alice, 7)), (2, 0, 2))

    def test_udp_drops_old_input_and_releases_movement(self):
        alice, alice_id, token, _ = self.join("Alice")
        bob, bob_id, _, _ = self.join("Bob")
        udp = self.resources.enter_context(socket.socket(socket.AF_INET, socket.SOCK_DGRAM))
        target = (self.address[0], self.udp_port)
        packets = [(token, 1, 0), (bytes(16), 100, 1), (token, 3, 8), (token, 2, 2)]
        for session, seq, moves in packets:
            udp.sendto(struct.pack(">BB16sIBhh", 1, 1, session, seq, moves, 0, 0), target)

        _, ack, players = player_state(until_message(alice, 4, lambda data: player_state(data)[1] == 3))
        self.assertEqual(ack, 3)
        self.assertEqual([row[0] for row in players], [alice_id, bob_id])
        self.assertGreater(coordinates(players[0])[0], 0)

        time.sleep(0.35)
        first_tick, _, _ = player_state(until_message(alice, 4))
        settled_tick, _, players = player_state(
            until_message(alice, 4, lambda data: player_state(data)[0] >= first_tick + 8)
        )
        _, ack, later = player_state(
            until_message(alice, 4, lambda data: player_state(data)[0] >= settled_tick + 4)
        )
        self.assertEqual(ack, 3)
        self.assertEqual(coordinates(later[0]), coordinates(players[0]))
        self.assertLessEqual(coordinates(later[0])[0], 2500)

        alice.close()
        _, ack, players = player_state(until_message(bob, 4, lambda data: len(player_state(data)[2]) == 1))
        self.assertEqual(ack, 0)
        self.assertEqual([row[0] for row in players], [bob_id])

    def test_control_frames_and_valid_chat_require_a_session(self):
        cases = (
            (frame(1, struct.pack(">H", 2) + text("Other")), 1),
            (frame(1, struct.pack(">H", 1) + b"\x00\x01\x1b"), 2),
            (HEADER.pack(262145, 1), 2),
            (frame(9, text("before HELLO")), 3),
        )
        for request, error in cases:
            with self.subTest(error=error):
                connection = self.connect()
                connection.sendall(request)
                payload = until_message(connection, 0x7F)
                self.assertEqual(struct.unpack_from(">H", payload)[0], error)
                self.assertEqual(connection.recv(1), b"")


class StoreTests(PeerTests):
    def setUp(self):
        super().setUp()
        directory = self.resources.enter_context(tempfile.TemporaryDirectory())
        self.path = Path(directory) / "world.vox"

    def test_saves_by_revision_and_reopens_with_the_last_edit(self):
        target = (0, 3, 1)
        with launch_server(BINARY, "--world", str(self.path)) as (self.address, self.udp_port):
            self.assertEqual(self.path.read_bytes()[:14], b"VOXW" + struct.pack(">HQ", 1, 0))
            alice, _, _, _ = self.join("Alice")
            alice.sendall(edit(1, 1, target, 1))
            self.assertEqual(struct.unpack(">IBQ", until_message(alice, 7)), (1, 0, 1))

            finish = time.monotonic() + 2
            while struct.unpack_from(">Q", self.path.read_bytes(), 6)[0] != 1:
                self.assertLess(time.monotonic(), finish, "Periodic save did not write revision 1")
                time.sleep(0.02)

            second = subprocess.run(
                [BINARY, "--world", str(self.path), "--tcp-port", "0", "--udp-port", "0"],
                capture_output=True, text=True, timeout=3,
            )
            self.assertNotEqual(second.returncode, 0)
            self.assertIn("Lock world", second.stderr)

            alice.sendall(edit(2, 2, (0, 3, 1), 0))
            self.assertEqual(struct.unpack(">IBQ", until_message(alice, 7)), (2, 0, 2))
            alice.close()

        with launch_server(BINARY, "--world", str(self.path)) as (self.address, self.udp_port):
            connection, _, _, world = self.join("Alice")
            self.assertEqual(struct.unpack_from(">Q", world)[0], 2)
            self.assertEqual(world[block_offset(*target)], 0)
            self.assertEqual(world[block_offset(0, 3, 0)], 3)
            connection.close()

    def test_rejects_corrupt_world_without_overwriting_it(self):
        previous = b"unrecognized file contents"
        self.path.write_bytes(previous)
        failed = subprocess.run(
            [BINARY, "--world", str(self.path), "--tcp-port", "0", "--udp-port", "0"],
            capture_output=True, text=True, timeout=3,
        )
        self.assertNotEqual(failed.returncode, 0)
        self.assertIn("Load world", failed.stderr)
        self.assertEqual(self.path.read_bytes(), previous)


class LuaTests(PeerTests):
    def setUp(self):
        if not RUN_LUA:
            self.skipTest("optional Lua build")
        super().setUp()
        directory = self.resources.enter_context(tempfile.TemporaryDirectory())
        self.directory = Path(directory)
        self.script = self.directory / "generator.lua"

    def test_regenerates_from_seed_and_reuses_existing_world(self):
        self.script.write_text(
            "function generate(seed)\n"
            "    set_block(seed % 16, 1, -2, PLANKS)\n"
            "    set_block(0, 0, 0, math.random(1, 4))\n"
            "end\n"
        )
        save = self.directory / "world.vox"
        with launch_server(BINARY, "--lua", str(self.script), "--seed", "7", "--world", str(save)) as ports:
            self.address, self.udp_port = ports
            connection, _, _, first = self.join("Viewer")
            self.assertEqual(first[block_offset(7, 1, -2)], 4)
            self.assertEqual(first[block_offset(8, 1, -2)], 0)
            self.assertNotEqual(first[block_offset(0, 0, 0)], 0)
            connection.close()

        with launch_server(BINARY, "--lua", str(self.script), "--seed", "7") as ports:
            self.address, self.udp_port = ports
            connection, _, _, regenerated = self.join("Viewer")
            self.assertEqual(first, regenerated)
            connection.close()

        self.script.unlink()
        with launch_server(BINARY, "--lua", str(self.script), "--seed", "8", "--world", str(save)) as ports:
            self.address, self.udp_port = ports
            connection, _, _, loaded = self.join("Viewer")
            self.assertEqual(first, loaded)
            connection.close()

    def test_fails_invalid_and_nonterminating_scripts_without_saving(self):
        errors = (
            ("function generate(seed) set_block(1000, 0, 0, 1) end", "invalid coordinate"),
            ("function generate(seed) while true do end end", "instruction limit"),
            ("number = 42", "must define generate(seed)"),
        )
        save = self.directory / "world.vox"
        for source, expected_error in errors:
            with self.subTest(error=expected_error):
                self.script.write_text(source)
                failed = subprocess.run(
                    [BINARY, "--lua", str(self.script), "--world", str(save),
                     "--tcp-port", "0", "--udp-port", "0"],
                    capture_output=True, text=True, timeout=3,
                )
                self.assertNotEqual(failed.returncode, 0)
                self.assertIn(expected_error, failed.stderr)
                self.assertFalse(save.exists())


if __name__ == "__main__":
    BINARY = str(Path(sys.argv.pop(1)).resolve())
    RUN_LUA = "--lua-tests" in sys.argv
    if RUN_LUA:
        sys.argv.remove("--lua-tests")
    unittest.main()
