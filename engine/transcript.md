# A transcript, on synthetic input

`tests/transcript.sh PROGRAM` made this with the proved build of 2026-12-27, whose SHA-256 is `b58d9cb059fb8eb9b9c4bc11ab1e01bd051d0e7ff77c61a3409d27204a4086e3`. `events.jsonl` is the shared fixture. `damaged.jsonl` is the same with its second frame cut short and its third missing.

The third command gives what specification 02 expects of the fixture: 2 calls, 1 duplicate, 190 tokens in total, 90 fresh and 7 of reasoning. In the fourth every total is null, because one frame was refused. The last is a session with a synthetic host, and not with Entomatica.

```text
$ ento-zon version --json
{"name":"ento-zon","version":"0.2.0","wire_versions":[1],"toolchain":"anthropics/rattle@3237c1496bb7566637d2bacf51c67d8c984d4e56","build":"safety-proved","topics":["task.lifecycle","run.model","turn.usage","task.outcome"],"features":{"validate":true,"summarize":true,"replay":true,"addon":true}}
(exit status 0)

$ ento-zon validate --stdin < events.jsonl
{"report":"validation","version":1,"coverage":"complete","reasons":[],"frames":8,"accepted":7,"duplicates":1,"amendments":1,"stale":0,"held":0,"conflicting":0,"rejected":0,"unsupported":0,"unique_events":6}
(exit status 0)

$ ento-zon summarize --stdin < events.jsonl
{"report":"summary","version":1,"coverage":"complete","reasons":[],"frames":8,"accepted":7,"duplicates":1,"amendments":1,"stale":0,"held":0,"conflicting":0,"rejected":0,"unsupported":0,"unique_events":6,"tasks":1,"states":{"queued":0,"starting":0,"running":0,"review":0,"failed":0,"done":1},"unique_calls":2,"input":160,"cache_read":100,"cache_write":0,"output":30,"reasoning":7,"reasoning_ms":null,"call_elapsed_ms":null,"tool_wait_ms":null,"total":190,"fresh":90,"non_reasoning_output":23,"unknown_calls":{"input":0,"cache_read":0,"cache_write":0,"output":0,"reasoning":0,"reasoning_ms":2,"call_elapsed_ms":2,"tool_wait_ms":2},"estimated_calls":{"input":0,"cache_read":0,"cache_write":0,"output":0,"reasoning":0,"reasoning_ms":0,"call_elapsed_ms":0,"tool_wait_ms":0},"task_elapsed_ms":20000,"served_effort":null,"verdict":"pass","check_pass_count":1,"check_fail_count":0,"correction_count":0,"eligible_for_live_selection":false}
(exit status 0)

$ ento-zon summarize --stdin < damaged.jsonl
frame 2: syntax
{"report":"summary","version":1,"coverage":"incomplete","reasons":["rejected_frames","sequence_gap"],"frames":7,"accepted":6,"duplicates":0,"amendments":1,"stale":0,"held":0,"conflicting":0,"rejected":1,"unsupported":0,"unique_events":5,"tasks":null,"states":{"queued":null,"starting":null,"running":null,"review":null,"failed":null,"done":null},"unique_calls":null,"input":null,"cache_read":null,"cache_write":null,"output":null,"reasoning":null,"reasoning_ms":null,"call_elapsed_ms":null,"tool_wait_ms":null,"total":null,"fresh":null,"non_reasoning_output":null,"unknown_calls":{"input":null,"cache_read":null,"cache_write":null,"output":null,"reasoning":null,"reasoning_ms":null,"call_elapsed_ms":null,"tool_wait_ms":null},"estimated_calls":{"input":null,"cache_read":null,"cache_write":null,"output":null,"reasoning":null,"reasoning_ms":null,"call_elapsed_ms":null,"tool_wait_ms":null},"task_elapsed_ms":null,"served_effort":null,"verdict":null,"check_pass_count":null,"check_fail_count":null,"correction_count":null,"eligible_for_live_selection":false}
(exit status 3)

$ ento-zon replay --input events.jsonl
{"report":"summary","version":1,"coverage":"complete","reasons":[],"frames":8,"accepted":7,"duplicates":1,"amendments":1,"stale":0,"held":0,"conflicting":0,"rejected":0,"unsupported":0,"unique_events":6,"tasks":1,"states":{"queued":0,"starting":0,"running":0,"review":0,"failed":0,"done":1},"unique_calls":2,"input":160,"cache_read":100,"cache_write":0,"output":30,"reasoning":7,"reasoning_ms":null,"call_elapsed_ms":null,"tool_wait_ms":null,"total":190,"fresh":90,"non_reasoning_output":23,"unknown_calls":{"input":0,"cache_read":0,"cache_write":0,"output":0,"reasoning":0,"reasoning_ms":2,"call_elapsed_ms":2,"tool_wait_ms":2},"estimated_calls":{"input":0,"cache_read":0,"cache_write":0,"output":0,"reasoning":0,"reasoning_ms":0,"call_elapsed_ms":0,"tool_wait_ms":0},"task_elapsed_ms":20000,"served_effort":null,"verdict":"pass","check_pass_count":1,"check_fail_count":0,"correction_count":0,"eligible_for_live_selection":false}
(exit status 0)

$ python3 tests/host.py ento-zon --show
host   {"id":"h1","method":"hello","params":{"protocol":1,"nonce":"demo","grants":["task.lifecycle"]}}
engine {"id":"h1","result":{"protocol":1,"nonce":"demo","id":"ento.zon"}}
engine {"id":"snapshot","method":"snapshot","params":{"topic":"task.lifecycle"}}
host   {"id":"snapshot","result":{"records":[{"task_id":"t1","event_id":"e-t1","revision":1,"state":"starting","elapsed_ms":0}],"next":null,"cursor":"cut"}}
engine {"id":"subscribe","method":"subscribe","params":{"topics":["task.lifecycle"],"cursor":"cut"}}
host   {"id":"subscribe","result":{"topics":["task.lifecycle"],"stream":"s1"}}
host   {"method":"event","params":{"stream":"s1","seq":1,"topic":"task.lifecycle","record":{"task_id":"t1","event_id":"e-t1","revision":2,"state":"done","elapsed_ms":9200}}}
engine {"id":"ack","method":"ack","params":{"stream":"s1","seq":1}}
host   {"id":"ack","result":{"cursor":"c1"}}
host   {"id":"h2","method":"health","params":{}}
engine {"id":"h2","result":{"state":"active","accepted":2,"dropped":0}}
host   {"id":"h3","method":"shutdown","params":{"reason":"stop"}}
engine {"id":"h3","result":{}}
```
