# A transcript, on synthetic input

`tests/transcript.sh PROGRAM` made this with the stage 0 build of 2026-12-27, whose SHA-256 is `81896a7790896d8f6b25c0eda2c5be22155e6e1516ef2275757f0c1af9cca2b0`. `events.jsonl` is the shared fixture. `damaged.jsonl` is the same with its second frame cut short and its third missing.

The third command gives what specification 02 expects of the fixture: 2 calls, 1 duplicate, 190 tokens in total, 90 fresh and 7 of reasoning. In the fourth every total is null, because one frame was refused.

```text
$ ento-zon version --json
{"name":"ento-zon","version":"0.1.0","wire_versions":[1],"toolchain":"anthropics/rattle@3237c1496bb7566637d2bacf51c67d8c984d4e56","build":"stage0-unproved","topics":["task.lifecycle","run.model","turn.usage","task.outcome"],"features":{"validate":true,"summarize":true,"replay":false,"addon":false}}
(exit status 0)

$ ento-zon validate --stdin < events.jsonl
{"report":"validation","version":1,"coverage":"complete","reasons":[],"frames":8,"accepted":7,"duplicates":1,"amendments":1,"stale":0,"held":0,"conflicting":0,"rejected":0,"unsupported":0,"unique_events":6}
(exit status 0)

$ ento-zon summarize --stdin < events.jsonl
{"report":"summary","version":1,"coverage":"complete","reasons":[],"frames":8,"accepted":7,"duplicates":1,"amendments":1,"stale":0,"held":0,"conflicting":0,"rejected":0,"unsupported":0,"unique_events":6,"tasks":1,"states":{"queued":0,"running":0,"review":0,"done":1,"failed":0,"cancelled":0},"unique_calls":2,"input":160,"cache_read":100,"cache_write":0,"output":30,"reasoning":7,"reasoning_ms":null,"call_elapsed_ms":null,"tool_wait_ms":null,"total":190,"fresh":90,"non_reasoning_output":23,"unknown_calls":{"input":0,"cache_read":0,"cache_write":0,"output":0,"reasoning":0,"reasoning_ms":2,"call_elapsed_ms":2,"tool_wait_ms":2},"task_elapsed_ms":20000,"served_effort":null,"verdict":"pass","check_pass_count":1,"check_fail_count":0,"correction_count":0,"eligible_for_live_selection":false}
(exit status 0)

$ ento-zon summarize --stdin < damaged.jsonl
frame 2: syntax
{"report":"summary","version":1,"coverage":"incomplete","reasons":["rejected_frames","sequence_gap"],"frames":7,"accepted":6,"duplicates":0,"amendments":1,"stale":0,"held":0,"conflicting":0,"rejected":1,"unsupported":0,"unique_events":5,"tasks":null,"states":{"queued":null,"running":null,"review":null,"done":null,"failed":null,"cancelled":null},"unique_calls":null,"input":null,"cache_read":null,"cache_write":null,"output":null,"reasoning":null,"reasoning_ms":null,"call_elapsed_ms":null,"tool_wait_ms":null,"total":null,"fresh":null,"non_reasoning_output":null,"unknown_calls":{"input":null,"cache_read":null,"cache_write":null,"output":null,"reasoning":null,"reasoning_ms":null,"call_elapsed_ms":null,"tool_wait_ms":null},"task_elapsed_ms":null,"served_effort":null,"verdict":null,"check_pass_count":null,"check_fail_count":null,"correction_count":null,"eligible_for_live_selection":false}
(exit status 3)

$ ento-zon replay --input events.jsonl
unavailable: replay and addon aren't in this version
(exit status 2)
```
