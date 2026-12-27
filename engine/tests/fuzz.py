#!/usr/bin/env python3
"""fuzz.py PROGRAM --out FOLDER [--minutes N] [--workers N] [--seed N]

Feeds the engine random, damaged and extreme input, and compares every byte that it prints and its exit status with
a second implementation of the same rules, which is the `Model` below. All input is made here, and none is real.

The engine is built without proofs, so a wrong index would be undefined and might not crash. That is why this
compares whole results. It is for a disposable machine: it uses every processor that it is given.

A case is made from the seed, the worker and the case's number alone. A case that differs is saved in FOLDER.
"""

import argparse
import collections
import json
import multiprocessing
import os
import random
import re
import signal
import subprocess
import sys
import time

LARGEST = 9007199254740991
FRAME = 65536
RECORDS = 4096
STREAMS = 5

STATES = ["queued", "starting", "running", "review", "failed", "done"]
VERDICTS = ["unreviewed", "pass"]
EFFORTS = ["minimal", "low", "medium", "high", "xhigh", "max"]
METHODS = ["reported", "derived", "estimated", "unknown"]
REASONS = ["unsupported", "withheld", "absent_marker", "ambiguous_owner", "baseline_missing", "reset",
           "interrupted", "parse_error", "expired", "gap"]
METRICS = ["input", "cache_read", "cache_write", "output", "reasoning", "reasoning_ms", "elapsed_ms", "tool_wait_ms"]
SHOWN = METRICS[:5] + ["reasoning_ms", "call_elapsed_ms", "tool_wait_ms"]
UNSUPPORTED = {"unknown_method", "unknown_topic", "unknown_value"}

# For a frame that isn't valid JSON, the first fault that a reader meets depends on its order. Any of these will do.
BROKEN = "syntax|too_deep|too_many_members|duplicate_key"


# ---- The second implementation

class Refused(Exception):
    pass


class Number(str):
    """A number as it was written."""


def pairs(items):
    if len(items) > 64 or len({key for key, _ in items}) != len(items):
        raise Refused(BROKEN)
    return dict(items)


def constant(_):
    raise Refused(BROKEN)


DECODER = json.JSONDecoder(object_pairs_hook=pairs, parse_int=Number, parse_float=Number, parse_constant=constant)


def check_value(value, depth):
    if isinstance(value, (dict, list)):
        if depth > 16:
            raise Refused(BROKEN)
        for item in value.items() if isinstance(value, dict) else ((None, it) for it in value):
            if item[0] is not None:
                check_value(item[0], depth)
            check_value(item[1], depth + 1)
    elif isinstance(value, str) and not isinstance(value, Number):
        if any(0xD800 <= ord(it) <= 0xDFFF for it in value):
            raise Refused(BROKEN)


def parse(frame):
    try:
        text = frame.decode("utf-8")
        body = text.strip(" \t\r")
        value, end = DECODER.raw_decode(body)
    except (UnicodeDecodeError, ValueError, RecursionError):
        raise Refused(BROKEN) from None
    if end != len(body) or not isinstance(value, dict):
        raise Refused(BROKEN)
    check_value(value, 1)
    return value


def find(where, name):
    if not isinstance(where, dict):
        raise Refused("wrong_type")
    if name not in where:
        raise Refused("missing_field")
    return where[name]


def is_text(value):
    return isinstance(value, str) and not isinstance(value, Number)


def label(where, name, may_be_null=False):
    value = find(where, name)
    if value is None and may_be_null:
        return None
    if not is_text(value):
        raise Refused("wrong_type")
    if not 1 <= len(value) <= 128 or any(not 0x21 <= ord(it) <= 0x7E for it in value):
        raise Refused("bad_identifier")
    return value


def token(where, name):
    value = label(where, name)
    if not re.fullmatch("[A-Za-z0-9_-]+", value):
        raise Refused("bad_identifier")
    return value


def counter_of(value):
    if not isinstance(value, Number):
        raise Refused("wrong_type")
    if not re.fullmatch("[0-9]+", value) or len(value) > 16 or int(value) > LARGEST:
        raise Refused("bad_counter")
    return int(value)


def counter(where, name):
    return counter_of(find(where, name))


def positive(where, name):
    value = counter(where, name)
    if value == 0:
        raise Refused("bad_counter")
    return value


def word(where, name, words, may_be_null=False):
    value = find(where, name)
    if value is None and may_be_null:
        return None
    if not is_text(value):
        raise Refused("wrong_type")
    if value not in words:
        raise Refused("unknown_value")
    return value


def has_only(where, count):
    if not isinstance(where, dict):
        raise Refused("wrong_type")
    if len(where) != count:
        raise Refused("unknown_field")


def metric(record, index):
    it = find(record, METRICS[index])
    unit = word(it, "unit", ["tokens", "ms"])
    method = word(it, "method", METHODS)
    reason = word(it, "reason", REASONS, True)
    value = find(it, "value")
    has_only(it, 4)
    known = value is not None
    number = counter_of(value) if known else None
    if unit != ("tokens" if index < 5 else "ms") or (method != "unknown") != known or (reason is not None) == known:
        raise Refused("inconsistent")
    return number, method, reason


def payload_of(topic, record):
    if topic == "task.lifecycle":
        it = ("lifecycle", word(record, "state", STATES), counter(record, "elapsed_ms"))
        has_only(record, 5)
    elif topic == "run.model":
        it = ("model", token(record, "run_id"), label(record, "provider"), label(record, "requested_model"),
              label(record, "served_model", True), word(record, "requested_effort", EFFORTS, True),
              word(record, "served_effort", EFFORTS, True), label(record, "permission_class"))
        has_only(record, 10)
    elif topic == "turn.usage":
        it = ("usage", token(record, "run_id"), token(record, "prompt_id"), token(record, "turn_id"),
              token(record, "call_id"), tuple(metric(record, index) for index in range(8)))
        has_only(record, 15)
        for part, whole in (1, 0), (4, 3):
            if it[5][part][0] is not None and it[5][whole][0] is not None and it[5][part][0] > it[5][whole][0]:
                raise Refused("inconsistent")
    elif topic == "task.outcome":
        it = ("outcome", word(record, "verdict", VERDICTS), counter(record, "check_pass_count"),
              counter(record, "check_fail_count"), counter(record, "correction_count"),
              label(record, "interruption_class"), label(record, "evidence_kind"))
        has_only(record, 9)
    else:
        raise Refused("unknown_topic")
    return it


class Tally:
    def __init__(self):
        self.sum, self.known, self.unknown, self.estimated = 0, 0, 0, 0

    def add(self, value):
        if value is None:
            self.unknown += 1
            return
        self.known += 1
        if self.sum is not None:
            self.sum = self.sum + value if self.sum + value <= LARGEST else None

    @property
    def total(self):
        return self.sum if self.known and not self.unknown and not self.estimated else None

    @property
    def is_over(self):
        return self.sum is None


class Model:
    def __init__(self):
        self.counts = collections.Counter()
        self.events = {}
        self.last = {}
        self.gap = self.full = False
        self.listed = []

    def frames(self, data):
        """The frames of the input, each as bytes or as the code of a refusal."""
        lines = data.split(b"\n")
        for line in lines[:-1]:
            yield "oversized" if len(line) >= FRAME else line
        if lines[-1]:
            yield "oversized" if len(lines[-1]) >= FRAME else "truncated"

    def read(self, data):
        for frame in self.frames(data):
            self.counts["frames"] += 1
            try:
                if isinstance(frame, str):
                    raise Refused(frame)
                change = self.take(parse(frame))
            except Refused as refusal:
                code = refusal.args[0]
                self.counts["unsupported" if code in UNSUPPORTED else "rejected"] += 1
                self.note(code)
                continue
            if change == "full":
                self.full = True
                self.note("capacity")
                return
            self.counts[change] += 1
            if change == "held":
                self.note("revision_gap")
            elif change == "conflicting":
                self.note("conflict")

    def note(self, code):
        if len(self.listed) < 20:
            self.listed.append("frame %d: (%s)" % (self.counts["frames"], code))

    def take(self, frame):
        method = frame.get("method")
        if not is_text(method) or method != "event":
            raise Refused("unknown_method")
        params = find(frame, "params")
        has_only(frame, 2)
        stream, sequence = token(params, "stream"), positive(params, "seq")
        topic, record = find(params, "topic"), find(params, "record")
        has_only(params, 4)

        if stream not in self.last:
            if len(self.last) == STREAMS:
                return "full"
            self.last[stream] = 0
        if sequence > self.last[stream] + 1:
            self.gap = True
        self.last[stream] = max(self.last[stream], sequence)

        payload = payload_of(topic if is_text(topic) else None, record)
        name, task = token(record, "event_id"), token(record, "task_id")
        return self.apply(name, task, positive(record, "revision"), payload)

    def apply(self, name, task, revision, payload):
        it = self.events.get(name)
        if it is None:
            if len(self.events) == RECORDS:
                return "full"
            first = revision == 1
            self.events[name] = {"task": task, "applied": int(first), "highest": revision, "bad": False,
                                 "payload": payload if first else None}
            return "accepted" if first else "held"
        moved = it["payload"] is not None and it["payload"][0] != payload[0]
        if it["bad"] or it["task"] != task or moved:
            it["bad"] = True
            return "conflicting"
        it["highest"] = max(it["highest"], revision)
        if revision == it["applied"] + 1:
            it["applied"], it["payload"] = revision, payload
            if revision > 1:
                self.counts["amendments"] += 1
            return "accepted"
        if revision > it["applied"]:
            return "held"
        if revision < it["applied"]:
            return "stale"
        if payload == it["payload"]:
            return "duplicates"
        it["bad"] = True
        return "conflicting"

    def report(self, has_aggregate):
        records = list(self.events.values())
        settled = [it for it in records if not it["bad"] and it["applied"] == it["highest"]]
        conflicts = sum(it["bad"] for it in records)
        gaps = len(records) - conflicts - len(settled)

        states, metrics = collections.Counter(), [Tally() for _ in range(8)]
        elapsed, passed, failed, corrected = Tally(), Tally(), Tally(), Tally()
        last_state, reviewed, calls, shared = {}, set(), set(), 0
        efforts, verdicts = set(), set()
        for it in settled:
            topic, *rest = it["payload"]
            if topic == "lifecycle":
                last_state[it["task"]] = rest
            elif topic == "model":
                efforts.add(rest[5])
            elif topic == "usage":
                call = it["task"], rest[0], rest[3]
                if call in calls:
                    shared += 1
                    continue
                calls.add(call)
                for tally, (value, method, _) in zip(metrics, rest[4]):
                    if method == "estimated":
                        tally.estimated += 1
                    else:
                        tally.add(value)
            else:
                reviewed.add(it["task"])
                verdicts.add(rest[0])
                passed.add(rest[1])
                failed.add(rest[2])
                corrected.add(rest[3])
        tasks = {it["task"] for it in records}
        for state, time_spent in last_state.values():
            states[state] += 1
            elapsed.add(time_spent)
        for _ in tasks - last_state.keys():
            elapsed.add(None)
        for _ in tasks - reviewed:
            for tally in passed, failed, corrected:
                tally.add(None)

        is_over = any(it.is_over for it in [*metrics, elapsed, passed, failed, corrected])
        c = self.counts
        reasons = [name for holds, name in [
            (c["frames"] == 0, "empty_input"), (c["rejected"], "rejected_frames"),
            (c["unsupported"], "unsupported_frames"), (self.gap, "sequence_gap"), (gaps, "revision_gap"),
            (conflicts, "conflict"), (shared, "shared_call"), (is_over, "overflow"), (self.full, "capacity")] if holds]
        status = 6 if self.full or is_over else 3 if c["rejected"] else 4 if c["unsupported"] else 5 if reasons else 0
        out = {"report": "summary" if has_aggregate else "validation", "version": 1,
               "coverage": "incomplete" if reasons else "complete", "reasons": reasons}
        for name in ("frames", "accepted", "duplicates", "amendments", "stale", "held", "conflicting", "rejected",
                     "unsupported"):
            out[name] = c[name]
        out["unique_events"] = len(records)
        if has_aggregate:
            show = (lambda value: None) if reasons else (lambda value: value)
            out["tasks"] = show(len(tasks))
            out["states"] = {name: show(states[name]) for name in STATES}
            out["unique_calls"] = show(len(calls))
            totals = [it.total for it in metrics]
            for name, value in zip(SHOWN, totals):
                out[name] = show(value)
            total = None
            if totals[2] == 0 and totals[0] is not None and totals[3] is not None and totals[0] + totals[3] <= LARGEST:
                total = totals[0] + totals[3]
            out["total"] = show(total)
            out["fresh"] = show(total - totals[1] if None not in (total, totals[1]) and totals[1] <= total else None)
            out["non_reasoning_output"] = show(
                totals[3] - totals[4] if None not in (totals[3], totals[4]) and totals[4] <= totals[3] else None)
            out["unknown_calls"] = {name: show(it.unknown) for name, it in zip(SHOWN, metrics)}
            out["estimated_calls"] = {name: show(it.estimated) for name, it in zip(SHOWN, metrics)}
            out["task_elapsed_ms"] = show(elapsed.total)
            out["served_effort"] = show(next(iter(efforts)) if len(efforts) == 1 else None)
            out["verdict"] = show(next(iter(verdicts)) if len(verdicts) == 1 else None)
            out["check_pass_count"] = show(passed.total)
            out["check_fail_count"] = show(failed.total)
            out["correction_count"] = show(corrected.total)
            out["eligible_for_live_selection"] = False
        return status, json.dumps(out, separators=(",", ":")) + "\n"


# ---- Making input

NUMBERS = ["0", "1", "2", "7", "100", str(LARGEST), str(LARGEST - 1), str(LARGEST // 2), str(LARGEST // 2 + 1)]
BAD_NUMBERS = ["-1", "-0", "1.0", "1e3", "0e0", "0.5E-2", str(LARGEST + 1), "18446744073709551615",
               "18446744073709551616", "9" * 30, "00", "01", "+1", "1.", ".5", "1e", "NaN", "Infinity", "0x10"]
TOKENS = [b"{", b"}", b"[", b"]", b",", b":", b'"', b"\\", b"\\u0000", b"\\ud800", b"\\udc00", b"\\ud83d\\ude00",
          b"null", b"true", b"false", b"nul", b"\x00", b"\xff", b"\xc0\x80", b"\xed\xa0\x80", b"\xf4\x90\x80\x80",
          b"\xe2\x82\xac", b"\xf0\x9f\x98\x80", b"\r", b"\t", b"\x0b", b"\x7f", b"\xef\xbb\xbf", b"\n", b'""', b"{}",
          b"[]", b'"method"', b'"params"', b'"event"', b'"seq":', b'"record":{', b"-", b"0", b"1e5", b"9" * 40]


class Maker:
    def __init__(self, seed):
        self.r = random.Random(seed)

    def text(self, value):
        """A string, sometimes with needless escapes."""
        if self.r.random() < 0.97:
            return json.dumps(value)
        out = []
        for it in value:
            if self.r.random() < 0.5 and ord(it) < 0x10000:
                out.append(("\\u%04x" if self.r.random() < 0.5 else "\\u%04X") % ord(it))
            elif it == "/" and self.r.random() < 0.5:
                out.append("\\/")
            else:
                out.append(json.dumps(it)[1:-1])
        return '"%s"' % "".join(out)

    def blank(self):
        return "" if self.r.random() < 0.98 else "".join(self.r.choices(" \t\r", k=self.r.randint(1, 5)))

    def thing(self, members):
        members = list(members)
        if self.r.random() < 0.1:
            self.r.shuffle(members)
        b = self.blank
        return "{" + b() + ",".join(b() + self.text(k) + b() + ":" + b() + v + b() for k, v in members) + "}"

    def odd_label(self):
        r = self.r
        return r.choice(["", " ", "a b", "é", "\u0000", "\x7f", "😀", "x" * 127, "x" * 128, "x" * 129, "x" * 500,
                         "~" * 128, "!", "a.b", "-", "A_z-9", '"', "\\", "CANARY-7f3a", "é" * 128])

    def label(self, prefix, count):
        if self.r.random() < 0.002:
            return self.text(self.odd_label())
        return self.text("%s%d" % (prefix, self.r.randint(1, count)))

    def number(self):
        r = self.r.random()
        if r < 0.002:
            return self.r.choice(BAD_NUMBERS)
        if r < 0.05:
            return self.r.choice(NUMBERS)
        return str(self.r.randint(0, 10 ** self.r.randint(1, 6)))

    def pick(self, words, may_be_null=False):
        r = self.r.random()
        if r < 0.002:
            return self.r.choice(['"else"', "null", "1", '""', "{}", "[]", "true", '"%s"' % words[0].upper()])
        if may_be_null and r < 0.3:
            return "null"
        return self.text(self.r.choice(words))

    def metric(self, index, known_chance, low=None):
        r = self.r
        unit = "tokens" if index < 5 else "ms"
        if r.random() < 0.002:
            unit = r.choice(["tokens", "ms", "s"])
        known = r.random() < known_chance
        value = low if low is not None else self.number()
        members = [("value", value if known else "null"), ("unit", self.text(unit)),
                   ("method", self.text(r.choice(METHODS[:3]) if known else "unknown")),
                   ("reason", "null" if known else self.text(r.choice(REASONS)))]
        if r.random() < 0.003:
            members[r.randrange(4)] = r.choice([("value", "0"), ("value", "null"), ("reason", '"gap"'),
                                                ("method", '"unknown"'), ("extra", "1")])
        return self.thing(members)

    def record(self, topic, shape):
        r = self.r
        ids = [("task_id", self.label("t", shape["tasks"])), ("event_id", self.label("e", shape["events"])),
               ("revision", str(r.choices([1, 2, 3, 4], weights=shape["revisions"])[0]))]
        if topic == "task.lifecycle":
            return ids + [("state", self.pick(STATES)), ("elapsed_ms", self.number())]
        if topic == "run.model":
            return ids + [("run_id", self.label("r", 3)), ("provider", self.label("p", 2)),
                          ("requested_model", self.label("m", 2)),
                          ("served_model", "null" if r.random() < 0.2 else self.label("m", 2)),
                          ("requested_effort", self.pick(EFFORTS, True)),
                          ("served_effort", self.pick(EFFORTS[: shape["efforts"]], shape["efforts"] > 1)),
                          ("permission_class", self.label("q", 2))]
        if topic == "task.outcome":
            return ids + [("verdict", self.pick(VERDICTS[-shape["verdicts"]:])), ("check_pass_count", self.number()),
                          ("check_fail_count", self.number()), ("correction_count", self.number()),
                          ("interruption_class", self.label("none", 1)), ("evidence_kind", self.label("check", 2))]
        known = shape["known"]
        whole = [r.randint(0, 5000), r.randint(0, 5000)]
        lows = [str(whole[0]), str(r.randint(0, whole[0])), "0" if r.random() < 0.9 else "3", str(whole[1]),
                str(r.randint(0, whole[1])), None, None, None]
        if r.random() < 0.03:
            lows[r.randrange(5)] = self.number()
        return ids + [("run_id", self.label("r", 3)), ("prompt_id", self.label("p", 3)),
                      ("turn_id", self.label("u", 3)), ("call_id", self.label("c", shape["calls"]))] + [
            (METRICS[index], self.metric(index, known, lows[index])) for index in range(8)]

    def stream(self, count, tidy):
        """Frames that mostly mean something. A tidy stream has only first and next revisions, in order."""
        r = self.r
        shape = {"tasks": r.choice([1, 2, 5, 20]), "events": r.choice([2, 8, 50, 5000]),
                 "calls": r.choice([2, 10, 100000]), "revisions": r.choice([[1, 0, 0, 0], [8, 3, 1, 0], [1, 1, 1, 1]]),
                 "efforts": r.choice([1, 1, 6]), "verdicts": r.choice([1, 1, 2]), "known": r.choice([1, 1, 0.9, 0.5])}
        topics = ["task.lifecycle", "run.model", "turn.usage", "task.outcome"]
        weights = [r.choice([0, 1, 4]) for _ in topics]
        if not any(weights):
            weights = [1, 1, 1, 1]
        next_in = collections.Counter()
        streams = r.choice([1, 1, 1, 2, 5, 6 if r.random() < 0.2 else 3])
        out, revisions, kinds, owners = [], collections.Counter(), {}, {}
        for number in range(count):
            topic = r.choices(topics, weights=weights)[0]
            record = self.record(topic, shape)
            if tidy:
                # Each event keeps its task and topic, and its revisions come one at a time.
                name = "e%d" % r.randint(1, shape["events"])
                topic = kinds.setdefault(name, topic)
                record = self.record(topic, shape)
                owner = owners.setdefault(name, record[0])
                revisions[name] += 1
                record[:3] = [owner, ("event_id", self.text(name)), ("revision", str(revisions[name]))]
                if topic == "turn.usage":
                    record = [(k, self.text("c" + name)) if k == "call_id" else (k, v) for k, v in record]
            source = "s%d" % r.randint(1, streams)
            next_in[source] += 1
            if not tidy and r.random() < 0.01:
                next_in[source] = max(1, next_in[source] + r.choice([-2, -1, 1, 5]))
            params = [("stream", self.text(source)), ("seq", str(next_in[source])), ("topic", self.text(topic)),
                      ("record", self.thing(record))]
            out.append(self.thing([("method", '"event"'), ("params", self.thing(params))]).encode())
            if r.random() < 0.05:
                out.append(r.choice(out[-5:]))
        return out

    def odd_value(self, depth):
        r = self.r
        kind = r.random()
        if depth > 0 and kind < 0.35:
            return self.thing((self.odd_label() if r.random() < 0.3 else "k%d" % i, self.odd_value(depth - 1))
                              for i in range(r.choice([0, 1, 2, 5])))
        if depth > 0 and kind < 0.6:
            return "[" + ",".join(self.odd_value(depth - 1) for _ in range(r.choice([0, 1, 2, 5]))) + "]"
        return r.choice([self.text(self.odd_label()), r.choice(NUMBERS), r.choice(BAD_NUMBERS), "null", "true",
                         "false", "tru", '"\\x"', '"\\ud800"', '"\\udc00x"', '"\\ud83d\\ude00"', '"\t"', '"open'])

    def edge(self):
        """One frame at a limit."""
        r = self.r
        kind = r.randrange(6)
        if kind == 0:
            depth = r.choice([14, 15, 16, 17, 40, 20000])
            opening, closing = r.choice([("[", "]"), ('{"a":', "}")])
            inner = opening * depth + ("1" if opening != "[" else "") + closing * depth
            return ('{"method":"other","x":%s}' % inner).encode()
        if kind == 1:
            count = r.choice([63, 64, 65, 200])
            names = ["k%d" % i for i in range(count)]
            if r.random() < 0.3:
                names[-1] = names[r.randrange(count - 1)]
            return self.thing((it, "0") for it in names).encode()
        if kind == 2:
            size = FRAME + r.choice([-3, -2, -1, 0, 1, 2, 5000])
            frame = self.stream(1, True)[0]
            pad = max(0, size - len(frame))
            at = r.choice([0, len(frame)])
            return frame[:at] + b" " * pad + frame[at:]
        if kind == 3:
            return ('{"method":%s}' % self.odd_value(3)).encode("utf-8", "surrogatepass")
        if kind == 4:
            return bytes(r.getrandbits(8) for _ in range(r.randint(0, 300)))
        return self.odd_value(r.randint(1, 18)).encode("utf-8", "surrogatepass")

    def damage(self, data):
        r = self.r
        data = bytearray(data)
        for _ in range(r.choice([1, 1, 1, 2, 4, 16])):
            if not data:
                break
            at = r.randrange(len(data))
            kind = r.randrange(8)
            if kind == 0:
                data[at] ^= 1 << r.randrange(8)
            elif kind == 1:
                data[at] = r.getrandbits(8)
            elif kind == 2:
                del data[at: at + r.choice([1, 1, 2, 8, 64])]
            elif kind in (3, 4):
                data[at:at] = r.choice(TOKENS)
            elif kind == 5:
                size = r.choice([1, 4, 30, 200])
                data[at:at] = data[at: at + size]
            elif kind == 6:
                other = r.randrange(len(data))
                size = r.choice([1, 4, 30])
                data[at: at + size] = data[other: other + size]
            else:
                size = r.choice([1, 2, 6])
                data[at: at + size] = r.choice(TOKENS)
        return bytes(data)

    def case(self):
        r = self.r
        kind = r.random()
        if kind < 0.35:
            frames = self.stream(r.choice([1, 3, 10, 40]), True)
        elif kind < 0.9:
            frames = self.stream(r.choice([1, 3, 10, 40]), False)
        elif kind < 0.9999:
            frames = self.stream(r.choice([1, 5]), True)
            for _ in range(r.choice([1, 2, 5])):
                frames.insert(r.randint(0, len(frames)), self.edge())
        else:
            frames = [self.thing([("method", '"event"'), ("params", self.thing([
                ("stream", '"s"'), ("seq", str(i + 1)), ("topic", '"task.lifecycle"'),
                ("record", self.thing([("task_id", '"t%d"' % (i % 900)), ("event_id", '"e%d"' % i), ("revision", "1"),
                                       ("state", '"done"'), ("elapsed_ms", "1")]))]))]).encode()
                      for i in range(RECORDS + r.choice([-1, 0, 1, 2]))]
        data = b"\n".join(frames) + (b"\n" if r.random() < 0.98 else b"")
        if 0.6 < kind < 0.9:
            data = self.damage(data)
        return data


# ---- Running

def run_engine(program, command, path, chunks, scratch):
    """Returns the exit status, output and messages. With chunks, the input comes through a pipe in those sizes."""
    with open(scratch + "/out", "w+b") as out, open(scratch + "/err", "w+b") as err:
        if chunks is None:
            with open(path, "rb") as source:
                process = subprocess.Popen([program, command, "--stdin"], stdin=source, stdout=out, stderr=err)
        else:
            process = subprocess.Popen([program, command, "--stdin"], stdin=subprocess.PIPE, stdout=out, stderr=err,
                                       bufsize=0)
            try:
                for chunk in chunks:
                    process.stdin.write(chunk)
                process.stdin.close()
            except BrokenPipeError:
                pass
        try:
            status = process.wait(60)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
            status = "no end after 60 s"
        out.seek(0)
        err.seek(0)
        return status, out.read(), err.read()


def difference(data, has_aggregate, status, out, err):
    """What is wrong, or None. The second value is the model."""
    model = Model()
    model.read(data)
    wanted, text = model.report(has_aggregate)
    if status != wanted:
        return "status %s, not %s" % (status, wanted), model
    if out != text.encode():
        return "output", model
    lines = err.decode("latin-1").split("\n")
    if lines.pop() != "" or len(lines) != len(model.listed) or not all(
            re.fullmatch(pattern, line) for pattern, line in zip(model.listed, lines)):
        return "messages", model
    return None, model


def work(options, worker, results):
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    scratch = "%s/fuzz-%d-%d" % ("/dev/shm" if os.path.isdir("/dev/shm") else options.out, os.getpid(), worker)
    os.makedirs(scratch, exist_ok=True)
    path = scratch + "/in"
    seen, saved, sent = collections.Counter(), collections.Counter(), time.monotonic()
    number = 0
    while time.time() < options.until:
        seed = "%d-%d-%d" % (options.seed, worker, number)
        number += 1
        maker = Maker(seed)
        data = maker.case()
        has_aggregate = maker.r.random() < 0.85
        chunks = None
        if maker.r.random() < 0.05:
            chunks, at = [], 0
            while at < len(data):
                size = maker.r.choice([1, 7, 100, 4096, 65535, 65536, 65537])
                chunks.append(data[at: at + size])
                at += size
                if len(chunks) > 300:
                    chunks.append(data[at:])
                    break
        with open(path, "wb") as file:
            file.write(data)
        status, out, err = run_engine(options.program, "summarize" if has_aggregate else "validate", path, chunks, scratch)
        problem, model = difference(data, has_aggregate, status, out, err)
        seen["cases"] += 1
        seen["frames"] += model.counts["frames"]
        seen["status %s" % status] += 1
        for line in err.decode("latin-1").split("\n")[:-1]:
            seen["code " + line.partition(": ")[2]] += 1
        if problem:
            seen["DIFFERENT"] += 1
            saved[problem] += 1
            if saved[problem] <= 3:
                name = "%s/%s" % (options.out, seed)
                with open(name + ".jsonl", "wb") as file:
                    file.write(data)
                wanted, text = model.report(has_aggregate)
                with open(name + ".txt", "w") as file:
                    file.write("%s\n%s, in pieces: %s\nstatus %s, wanted %s\nout    %r\nwanted %r\nerr    %r\nwanted %r\n" % (
                        problem, "summarize" if has_aggregate else "validate", chunks is not None, status, wanted, out,
                        text, err, model.listed))
        if time.monotonic() - sent > 5:
            results.put(seen)
            seen, sent = collections.Counter(), time.monotonic()
    results.put(seen)
    results.put(None)
    for name in os.listdir(scratch):
        os.remove(scratch + "/" + name)
    os.rmdir(scratch)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("program")
    parser.add_argument("--out", required=True)
    parser.add_argument("--minutes", type=float, default=1)
    parser.add_argument("--workers", type=int, default=os.cpu_count())
    parser.add_argument("--seed", type=int, default=1)
    options = parser.parse_args()
    options.program = os.path.realpath(options.program)
    options.until = time.time() + options.minutes * 60
    os.makedirs(options.out, exist_ok=True)

    results = multiprocessing.Queue()
    workers = [multiprocessing.Process(target=work, args=(options, it, results)) for it in range(options.workers)]
    for it in workers:
        it.start()
    total, left, start, printed = collections.Counter(), len(workers), time.monotonic(), 0
    while left:
        try:
            batch = results.get(timeout=120)
        except Exception:
            if any(it.is_alive() for it in workers):
                continue
            break
        if batch is None:
            left -= 1
        else:
            total += batch
        if time.monotonic() - printed > 60 or not left:
            printed = time.monotonic()
            print("%5d s  %s" % (printed - start, "  ".join("%s %d" % it for it in sorted(total.items()))), flush=True)
    crashed = [it.exitcode for it in workers if it.join() or it.exitcode]
    if crashed:
        print("%d workers ended early" % len(crashed))
    print("%d cases, %d different" % (total["cases"], total["DIFFERENT"]))
    sys.exit(1 if crashed or total["DIFFERENT"] or not total["cases"] else 0)


if __name__ == "__main__":
    main()
