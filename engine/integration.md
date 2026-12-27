# Integration note, lane 02

For the integration owner. The engine lane changes nothing outside `engine/`.

## Requests

1. **Wire one remote job.** Copy `engine/ci/engine.yml` to `.github/workflows/engine.yml`. It has read-only permission, no secrets, and pins each action by commit.
2. **Choose a licence** for this repository. A release is blocked until there is one.
3. **Decide whether Entomatica's sandbox may allow `rt_sigprocmask`.** Until it does, no Rattle program can run there as an add-on.

## The system call that blocks hosting

Entomatica's `src/addons/linux.rs` allows an add-on `read`, `write`, `mmap`, `munmap`, `brk`, `clock_gettime`, `exit` and `exit_group`, and answers any other call with `EPERM`. Rattle's runtime calls `rt_sigprocmask` before `main`, and stops the program if the answer is `EPERM`. That is in the runtime, so nothing in `engine/` can change it.

`rt_sigprocmask` (number 14 on x86-64) changes which signals the calling thread holds back. It reaches no file, network or other process, and `SIGKILL` can't be held back, so the host can still end an add-on. The CPU limit still holds as well: Entomatica sets the hard limit to the same 30 seconds as the soft one, and Linux answers the hard one with `SIGKILL`.

The runtime also calls `sysinfo`, `getrlimit` and `rt_sigaction`, and the full compiler's builds call `madvise`. The sandbox refuses these too, and the engine runs without them. Rattle's proof assumes that Linux answers the runtime's calls as usual, so the proof doesn't strictly cover a run in which they are refused.

| Entomatica's own test, `r-spring/entomatica@3f5be6c` | Sandbox as it is | With `rt_sigprocmask` allowed |
|---|---|---|
| `session_with_counter`, plain pipes | passes | passes |
| `isolated_counter`, the Linux sandbox | **fails** | passes |

Both the full compiler's build and the proved one gave these results, on Ubuntu 24.04 in WSL 2. The test had two changes: the add-on ID `ento.zon`, and the arguments `addon --stdio --expect-states 0,0,0,0,0,1`. `tests/host.py PROGRAM --strict` shows the failure without Entomatica.

## Contract questions

Each has a cautious answer in the code today. None of them changes a shared fixture. Two earlier ones are settled by what Entomatica shipped: the states are `queued`, `starting`, `running`, `review`, `failed` and `done`, and an identifier has 1 to 128 letters, digits, `_` and `-`.

| Question | Why it matters | What the engine does now |
|---|---|---|
| Does `input` include `cache_write`? | Specification 03 says to count writes once, but the wire has no field that says which convention was used. | It withholds `total` and `fresh` if any write isn't 0. |
| Which words may `verdict` have? | The fixture shows `unreviewed` and `pass`. Specification 03 also names partial, rejected and withdrawn outcomes. | It accepts those two, and calls any other unsupported. |
| Which words may an effort have? | No list is frozen. | It accepts `minimal`, `low`, `medium`, `high`, `xhigh` and `max`, or null. |
| How do two outcome events of one task combine? | Evidence can come from a check and from a user. | It adds their check counts, and prints a verdict only if all agree. |
| What does a second event for the same task, run and `call_id` mean? | Counting both would double the call. | It withholds every total. |
| How does an add-on give its totals to the host? | Protocol 1 delivers only `task.lifecycle`, and has no message for a result. | It keeps the ledger, answers `health`, and tells no totals. |
| May a frame have members that aren't listed? | Forward compatibility against silent drift. | It refuses the frame. |

**The next change.** Lane 03 has answered the first three, in its code that isn't merged yet. The engine doesn't follow these answers so far, because each change to it needs a new build and proof. It should once that code is merged, together with lane 04's reference.

- `input` includes cache reads and cache writes, and `output` includes reasoning. Then `fresh` is input without cache reads, plus output, and a cache write withholds nothing.
- `verdict` is `unreviewed`, `pass`, `pass_after_rework`, `partial`, `rejected` or `withdrawn`.
- `requested_effort` is `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`, `ultra`, `persistent` or null. `served_effort` is always null.

Until then a run with any other word than the engine's gives no totals, and says `unsupported_frames`.

`task.shape` isn't read yet, because its words aren't frozen. Its frames count as unsupported.

## Entry points

The engine is one executable and has no library interface. A caller gives it frames on standard input or in a file, and reads one line of JSON. A host talks to it over its standard input and output, and starts it as `addon` or `ento-zon addon --stdio`. `README.md` has the commands, the output and the exit statuses.
