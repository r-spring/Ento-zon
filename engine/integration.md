# Integration note, lane 02

For the integration owner. The engine lane changes nothing outside `engine/`.

## Settled requests

1. The engine will be written in Rust, for Windows and Linux.
2. The licence is PolyForm Noncommercial 1.0.0, in `LICENSE.md`.
3. Entomatica's Linux sandbox allows an add-on `rt_sigprocmask`, and keeps it.

A remote build job is still to be added with the engine.

## Contract questions

Each has a cautious answer, which the tests check. None of them changes a shared fixture. Two earlier ones are settled by what Entomatica shipped: the states are `queued`, `starting`, `running`, `review`, `failed` and `done`, and an identifier has 1 to 128 letters, digits, `_` and `-`.

| Question | Why it matters | What the tests expect now |
|---|---|---|
| Does `input` include `cache_write`? | Specification 03 says to count writes once, but the wire has no field that says which convention was used. | It withholds `total` and `fresh` if any write isn't 0. |
| Which words may `verdict` have? | The fixture shows `unreviewed` and `pass`. Specification 03 also names partial, rejected and withdrawn outcomes. | It accepts those two, and calls any other unsupported. |
| Which words may an effort have? | No list is frozen. | It accepts `minimal`, `low`, `medium`, `high`, `xhigh` and `max`, or null. |
| How do two outcome events of one task combine? | Evidence can come from a check and from a user. | It adds their check counts, and prints a verdict only if all agree. |
| What does a second event for the same task, run and `call_id` mean? | Counting both would double the call. | It withholds every total. |
| How does an add-on give its totals to the host? | Protocol 1 delivers only `task.lifecycle`, and has no message for a result. | It keeps the ledger, answers `health`, and tells no totals. |
| May a frame have members that aren't listed? | Forward compatibility against silent drift. | It refuses the frame. |

**The next change.** Lane 03 has answered the first three, in its code that isn't merged yet. The tests here don't follow these answers so far. They should once that code is merged, together with lane 04's reference.

- `input` includes cache reads and cache writes, and `output` includes reasoning. Then `fresh` is input without cache reads, plus output, and a cache write withholds nothing.
- `verdict` is `unreviewed`, `pass`, `pass_after_rework`, `partial`, `rejected` or `withdrawn`.
- `requested_effort` is `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, `ultra`, `persistent` or null. `served_effort` is always null.

Until then a run with any other word than those in the tests gives no totals, and says `unsupported_frames`.

`task.shape` isn't read yet, because its words aren't frozen. Its frames count as unsupported.

## Entry points

The engine is one executable and has no library interface. A caller gives it frames on standard input or in a file, and reads one line of JSON. A host talks to it over its standard input and output, and starts it as `addon` or `ento-zon addon --stdio`. `README.md` has the commands, the output and the exit statuses.
