# Synthetic interface pack v1

These examples are frozen for parallel work. They are not credentials, user sessions, production schemas or evidence for a model. Consume from the agreed Ento-zon revision. Workers may create additional scenarios only in their own test directories.

| File | Consumer | Rule |
|---|---|---|
| manifest.json | 01 | Same parsed declaration as Entomatica docs/counter.json. Preview exposes only six aggregate counts. |
| events.jsonl | 01, 02, 03, 04 | Eight LF-delimited event notifications in an already-established test stream. Use a fixture grant with lifecycle, run.model, turn.usage and task.outcome. Never send this full stream to the lifecycle-only counter. |
| expected.json | 02, 03, 04 | Compare the selected aggregate fields exactly. Independent derivation belongs in 04. |
| eligibility.json | 04, 05 | Separate population example with a metering hold. Never infer 100 roots from events.jsonl. |
| decisions.json | 05, 06 | Nine separate policy examples. They assume precomputed bounds. Never infer these bounds from the event or eligibility fixture. |

### Transport conventions

The fixture runner supplies a constant scope and epoch and accepts the reserved fixture provider only in synthetic mode. It injects a matched hello and subscription before events when testing the hosted codec. The flat standalone reader consumes just the event frames. A full-input replay is a fresh fixture run. Delivery sequence is distinct from logical identity. Frames 3 and 4 describe the same call. Frames 6 and 7 change the same outcome without duplicating its check. Two lifecycle events describe one task. No frame is a session total. Input includes cache reads. Output includes reasoning. The null served effort means unverified. The elapsed duration of the task cannot supply the missing durations of individual calls.

To derive the counter example from this stream, filter to lifecycle **before** assigning new stream sequences, retain only the last state per task, then count states. Expected done is one, all other preview counts zero. No attempt to reuse the fixture's transport cursors against a live host is permitted.

### Decision cases

Each case is an array of name, shallow replacements to base, expected status and expected selection. Replace whole nested objects. Units are integer basis points and synthetic cost units per accepted root. Higher quality and savings are better. Only B has paired evidence against C. A fails the absolute quality floor. All ordinary prerequisites are assumed satisfied except those explicitly varied. The locked case represents a user decision. Retain it without calling it a learned recommendation. Explain withheld alternatives and preserve every case's synthetic marker.

### Change request

Submit the proposed field, type, unit, null behavior, allowed grant, consuming lanes, example before and after, compatibility decision and privacy impact to the integration owner. Assign a new fixture revision for changed meaning. Keep the old fixture readable until all affected lanes migrate. No worker edits this pack to make their own output pass.
