#!/usr/bin/env python3
"""host.py PROGRAM [--show] [--strict]

A synthetic host for the engine's session, as Entomatica's docs/addons/v1/README.md defines protocol 1. It sends
only made-up records, and opens no board. With --show it prints one session and checks nothing else.

Each session runs under the limits that Entomatica sets on Linux: 128 MiB of address space, no file writes, an empty
environment, and its list of system calls with one more, `rt_sigprocmask`. Every program that Rattle builds makes that
call as it starts, and stops if it is refused, so Entomatica has to allow it before it can run this one. With --strict
the list is exactly Entomatica's. Nothing here makes the namespaces or the empty root, so passing says nothing about
isolation.
"""

import ctypes
import json
import os
import resource
import signal
import struct
import subprocess
import sys

TOPIC = "task.lifecycle"
STATES = ["queued", "starting", "running", "review", "failed", "done"]
FIXTURES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "specs", "fixtures")
PROGRAM = os.path.realpath(sys.argv[1])

# read, write, mmap, munmap, brk, exit, clock_gettime and exit_group, as in Entomatica's src/addons/linux.rs. The
# host starts a sealed image with execveat, and this starts the program with execve.
ALLOWED = [0, 1, 9, 11, 12, 60, 228, 231, 59]
if "--strict" not in sys.argv:
    ALLOWED.append(14)


def confine():
    libc = ctypes.CDLL(None, use_errno=True)
    steps = [(0x20, 0, 0, 4), (0x15, 1, 0, 0xC000003E), (0x06, 0, 0, 0x80000000), (0x20, 0, 0, 0)]
    for call in ALLOWED:
        steps += [(0x15, 0, 1, call), (0x06, 0, 0, 0x7FFF0000)]
    steps.append((0x06, 0, 0, 0x00050001))
    code = ctypes.create_string_buffer(b"".join(struct.pack("HBBI", *it) for it in steps))
    program = ctypes.create_string_buffer(struct.pack("HxxxxxxQ", len(steps), ctypes.addressof(code)))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_FSIZE, (0, 0))
    resource.setrlimit(resource.RLIMIT_CPU, (30, 30))
    resource.setrlimit(resource.RLIMIT_AS, (128 << 20, 128 << 20))
    if libc.prctl(38, 1, 0, 0, 0) != 0 or libc.prctl(22, 2, program, 0, 0) != 0:
        os._exit(125)


class Wrong(Exception):
    pass


def check(holds, what):
    if not holds:
        raise Wrong(what)


def record(task, revision, state, elapsed=0):
    return {"task_id": task, "event_id": "e-" + task, "revision": revision, "state": state, "elapsed_ms": elapsed}


class Session:
    def __init__(self, expected=None, shows=False):
        self.shows = shows
        if expected is None:
            arguments = ["addon"]
        else:
            arguments = ["ento-zon", "addon", "--stdio", "--expect-states", ",".join(map(str, expected))]
        self.child = subprocess.Popen(arguments, executable=PROGRAM, env={}, close_fds=False, preexec_fn=confine,
                                      stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.sequence = 0

    def write(self, line):
        if self.shows:
            print("host   " + line)
        try:
            self.child.stdin.write(line.encode() + b"\n")
            self.child.stdin.flush()
        except BrokenPipeError:
            pass

    def send(self, message):
        self.write(json.dumps(message, separators=(",", ":")))

    def read(self):
        line = self.child.stdout.readline()
        if not line.endswith(b"\n"):
            # Only now, since this waits for the engine's end.
            raise Wrong("the engine ended: %r" % self.child.stderr.read())
        if self.shows:
            print("engine " + line.decode().rstrip("\n"))
        return json.loads(line)

    def expect(self, wanted):
        found = self.read()
        check(found == wanted, "wanted %s, found %s" % (wanted, found))

    def hello(self):
        self.send({"id": "h1", "method": "hello", "params": {"protocol": 1, "nonce": "demo", "grants": [TOPIC]}})
        self.expect({"id": "h1", "result": {"protocol": 1, "nonce": "demo", "id": "ento.zon"}})
        self.expect({"id": "snapshot", "method": "snapshot", "params": {"topic": TOPIC}})

    def snapshot(self, records):
        """Gives the records in pages of 50, and accepts the subscription."""
        pages = [records[at: at + 50] for at in range(0, len(records), 50)] or [[]]
        for number, page in enumerate(pages, 1):
            following = "p%d" % number if number < len(pages) else None
            self.send({"id": "snapshot", "result": {"records": page, "next": following, "cursor": "cut"}})
            if following:
                self.expect({"id": "snapshot", "method": "snapshot", "params": {"topic": TOPIC, "page": following}})
        self.expect({"id": "subscribe", "method": "subscribe", "params": {"topics": [TOPIC], "cursor": "cut"}})
        self.send({"id": "subscribe", "result": {"topics": [TOPIC], "stream": "s1"}})

    def start(self, records=()):
        self.hello()
        self.snapshot(list(records))
        return self

    def event(self, it, sequence=None, stream="s1", topic=TOPIC):
        if sequence is None:
            self.sequence += 1
            sequence = self.sequence
        self.send({"method": "event", "params": {"stream": stream, "seq": sequence, "topic": topic, "record": it}})

    def acknowledged(self, sequence):
        self.expect({"id": "ack", "method": "ack", "params": {"stream": "s1", "seq": sequence}})
        self.send({"id": "ack", "result": {"cursor": "c%d" % sequence}})

    def health(self, state, accepted, dropped):
        self.send({"id": "h2", "method": "health", "params": {}})
        self.expect({"id": "h2", "result": {"state": state, "accepted": accepted, "dropped": dropped}})

    def stop(self, status=0):
        self.send({"id": "h3", "method": "shutdown", "params": {"reason": "stop"}})
        self.expect({"id": "h3", "result": {}})
        self.ends(status)

    def ends(self, status, message=None):
        """The engine has to end by itself, with nothing more to say on standard output."""
        found = self.child.wait(timeout=20)
        rest, errors = self.child.stdout.read(), self.child.stderr.read().decode()
        check(found == status, "it returned %s, not %s: %s" % (found, status, errors))
        check(rest == b"", "it wrote more: %r" % rest)
        check(message is None or errors.endswith(": %s\n" % message) or errors == message + "\n", "it said %r" % errors)


def too_slow(*_):
    raise TimeoutError("no answer in time")


def counts(**states):
    return [states.get(name, 0) for name in STATES]


# ---- Sessions that go well

def recovery():
    """The exchange in Entomatica's reference, but for the second subscription, which the engine never needs."""
    it = Session(counts(done=1)).start([record("t1", 1, "starting")])
    it.event(record("t1", 2, "running", 200))
    it.acknowledged(1)
    it.event(record("t1", 3, "done", 9200))
    it.acknowledged(2)
    it.health("active", 3, 0)
    it.stop()


def started_as_the_host_does():
    it = Session().start([])
    it.event(record("t1", 1, "queued"))
    it.acknowledged(1)
    it.health("active", 1, 0)
    it.stop()


def a_later_revision_in_the_snapshot():
    it = Session(counts(done=1, review=1)).start([record("t1", 7, "running"), record("t2", 3, "review")])
    it.event(record("t1", 8, "done", 5))
    it.acknowledged(1)
    it.health("active", 3, 0)
    it.stop()


def pages():
    it = Session(counts(running=120, done=1)).start([record("t%d" % n, 1, "running") for n in range(121)])
    it.event(record("t120", 2, "done"))
    it.acknowledged(1)
    it.health("active", 122, 0)
    it.stop()


def health_between_pages():
    it = Session()
    it.hello()
    it.health("active", 0, 0)
    it.snapshot([])
    it.stop()


def one_acknowledgement_at_a_time():
    """256 changes come before any answer, which is as many as the host sends."""
    it = Session(counts(running=256)).start()
    for n in range(256):
        it.event(record("t%d" % n, 1, "running"))
    it.expect({"id": "ack", "method": "ack", "params": {"stream": "s1", "seq": 1}})
    it.health("active", 256, 0)
    it.send({"id": "ack", "result": {"cursor": "c1"}})
    it.acknowledged(256)
    it.health("active", 256, 0)
    it.stop()


def redelivery():
    it = Session(counts(done=1)).start([record("t1", 1, "running")])
    it.event(record("t1", 2, "done", 4))
    it.acknowledged(1)
    it.event(record("t1", 2, "done", 4), sequence=1)
    it.health("active", 2, 0)
    it.stop()


def a_missing_revision():
    it = Session().start([record("t1", 1, "running")])
    it.event(record("t1", 3, "done"))
    it.acknowledged(1)
    it.health("stale", 1, 1)
    it.stop()


def the_largest_board():
    tasks = [record("t%d" % n, 1, "running") for n in range(4096)]
    it = Session(counts(running=4096)).start(tasks)
    it.health("active", 4096, 0)
    it.stop()


def the_same_as_the_command():
    """The lifecycle events of the shared fixture give the same states on both paths."""
    with open(os.path.join(FIXTURES, "events.jsonl"), encoding="utf-8") as file:
        frames = [json.loads(line) for line in file]
    records = [it["params"]["record"] for it in frames if it["params"]["topic"] == TOPIC]
    lines = [json.dumps({"method": "event", "params": {"stream": "s1", "seq": n, "topic": TOPIC, "record": it}})
             for n, it in enumerate(records, 1)]
    ran = subprocess.run([PROGRAM, "summarize", "--stdin"], input="\n".join([*lines, ""]).encode(), stdout=subprocess.PIPE)
    states = json.loads(ran.stdout)["states"]
    check(list(states) == STATES and states["done"] == 1, "the command gives %s" % states)
    it = Session(list(states.values())).start()
    for number, each in enumerate(records, 1):
        it.event(each)
        it.acknowledged(number)
    it.health("active", len(records), 0)
    it.stop()


def other_states_than_expected():
    Session(counts(done=1)).start([record("t1", 1, "running")]).stop(status=5)


# ---- Sessions that the engine has to end

def ends(name, status, message, act, starts=True):
    def run():
        it = Session()
        if starts:
            it.start([record("t1", 1, "running")])
        act(it)
        it.ends(status, message)
    run.__name__ = name
    return run


def hello_with(**changes):
    params = {"protocol": 1, "nonce": "demo", "grants": [TOPIC], **changes}
    return lambda it: it.send({"id": "h1", "method": "hello", "params": params})


def after_hello(act):
    def run(it):
        it.hello()
        act(it)
    return run


def too_many_tasks(it):
    it.hello()
    for page in range(82):
        rows = [record("t%d" % n, 1, "running") for n in range(page * 50, page * 50 + 50)]
        it.send({"id": "snapshot", "result": {"records": rows, "next": "p", "cursor": "cut"}})
        if page < 81:
            it.expect({"id": "snapshot", "method": "snapshot", "params": {"topic": TOPIC, "page": "p"}})


def shut(it):
    it.child.stdin.close()


OUT, BAD = "out_of_order", 3
ENDED = [
    ends("event-before-hello", BAD, OUT, lambda it: it.event(record("t1", 1, "done")), False),
    ends("health-before-hello", BAD, OUT, lambda it: it.send({"id": "h", "method": "health", "params": {}}), False),
    ends("answer-before-hello", BAD, OUT, lambda it: it.send({"id": "snapshot", "result": {}}), False),
    ends("another-version", 4, "unsupported_version", hello_with(protocol=2), False),
    ends("a-nonce-with-a-quote", BAD, "bad_identifier", hello_with(nonce='a"b'), False),
    ends("no-grant", 4, "unknown_topic", hello_with(grants=[]), False),
    ends("a-wider-grant", 4, "unknown_topic", hello_with(grants=[TOPIC, "turn.usage"]), False),
    ends("an-extra-field", BAD, "unknown_field", hello_with(path="x"), False),
    ends("a-second-hello", BAD, OUT, hello_with()),
    ends("event-before-the-stream", BAD, OUT, after_hello(lambda it: it.event(record("t1", 1, "done"))), False),
    ends("a-refused-snapshot", 5, "host_error", after_hello(
        lambda it: it.send({"id": "snapshot", "error": {"code": "denied", "retryable": False}})), False),
    ends("another-answer", BAD, OUT, after_hello(lambda it: it.send({"id": "ack", "result": {"cursor": "c"}})), False),
    ends("a-page-of-51", BAD, "inconsistent", after_hello(lambda it: it.send({"id": "snapshot", "result": {
        "records": [record("t%d" % n, 1, "done") for n in range(51)], "next": None, "cursor": "c"}})), False),
    ends("too-many-tasks", 6, "capacity", too_many_tasks, False),
    ends("a-foreign-stream", BAD, OUT, lambda it: it.event(record("t1", 2, "done"), stream="s2")),
    ends("an-ungranted-topic", 4, "unknown_topic", lambda it: it.event(
        {"task_id": "t1", "event_id": "e9", "revision": 1, "verdict": "pass", "check_pass_count": 1, "check_fail_count": 0,
         "correction_count": 0, "interruption_class": "none", "evidence_kind": "check"}, topic="task.outcome")),
    ends("a-skipped-sequence", 5, "sequence_gap", lambda it: it.event(record("t1", 2, "done"), sequence=2)),
    ends("a-contradiction", 5, "conflict", lambda it: it.event(record("t1", 1, "done"))),
    ends("a-private-field", BAD, "unknown_field", lambda it: it.event({**record("t1", 2, "done"), "title": "x"})),
    ends("an-unasked-answer", BAD, OUT, lambda it: it.send({"id": "ack", "result": {"cursor": "c"}})),
    ends("an-unknown-method", 4, "unknown_method", lambda it: it.send({"id": "x", "method": "run", "params": {}})),
    ends("an-unknown-reason", 4, "unknown_value", lambda it: it.send(
        {"id": "x", "method": "shutdown", "params": {"reason": "later"}})),
    ends("not-json", BAD, "syntax", lambda it: it.write("{")),
    ends("a-closed-pipe", 5, "closed", shut),
]

GOOD = [recovery, started_as_the_host_does, a_later_revision_in_the_snapshot, pages, health_between_pages,
        one_acknowledgement_at_a_time, redelivery, a_missing_revision, the_largest_board, the_same_as_the_command,
        other_states_than_expected]


def main():
    if "--show" in sys.argv:
        it = Session(shows=True).start([record("t1", 1, "starting")])
        it.event(record("t1", 2, "done", 9200))
        it.acknowledged(1)
        it.health("active", 2, 0)
        it.stop()
        return 0
    failures = 0
    signal.signal(signal.SIGALRM, too_slow)
    for run in GOOD + ENDED:
        signal.alarm(30)
        try:
            run()
        except (Wrong, OSError, ValueError, subprocess.TimeoutExpired) as fault:
            failures += 1
            print("FAIL session %s: %s" % (run.__name__, fault))
    print("%d sessions, %d failures" % (len(GOOD + ENDED), failures))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
