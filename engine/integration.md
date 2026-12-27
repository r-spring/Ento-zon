# Integration note, lane 02

For the integration owner. The engine lane changes nothing outside `engine/`.

## Requests

1. **Wire one remote job.** Copy `engine/ci/engine.yml` to `.github/workflows/engine.yml`. It has read-only permission, no secrets, and pins each action by commit.
2. **Choose a licence** for this repository. A release is blocked until there is one.

## Contract questions

Each has a cautious answer in the code today. None of them changes a shared fixture.

| Question | Why it matters | What the engine does now |
|---|---|---|
| Does `input` include `cache_write`? | Specification 03 says to count writes once, but the wire has no field that says which convention was used. | It withholds `total` and `fresh` if any write isn't 0. |
| Which words may `verdict` have? | The fixture shows `unreviewed` and `pass`. Specification 03 also names partial, rejected and withdrawn outcomes. | It accepts those two, and calls any other unsupported. |
| Which words may an effort have? | No list is frozen. | It accepts `minimal`, `low`, `medium`, `high`, `xhigh` and `max`, or null. |
| Is `starting` a state? | The preview counts it, and the protocol's table doesn't list it. The table has `cancelled`, which the preview lacks. | It follows the table, and calls `starting` unsupported. |
| How long may an identifier be? | No limit is given. | 64 bytes of visible ASCII. |
| How do two outcome events of one task combine? | Evidence can come from a check and from a user. | It adds their check counts, and prints a verdict only if all agree. |
| What does a second event for the same `call_id` mean? | Counting both would double the call. | It withholds every total. |
| May a frame have members that aren't listed? | Forward compatibility against silent drift. | It refuses the frame. |

`task.shape` isn't read yet, because its words aren't frozen. Its frames count as unsupported.

## Entry points

The engine is one executable and has no library interface. A caller gives it frames on standard input and reads one line of JSON. `README.md` has the commands, the output and the exit statuses. `replay --input` and `addon --stdio` answer that they are unavailable, and exit with 2.
