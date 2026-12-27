# 01 · Entomatica add-ons

**Decision to make** — Can the host let an independently released program observe a particular board without giving it the user's authority? Prove this with a disposable counter fixture. Ento-zon will be the first real add-on. A platform that cannot enforce the contract stays in preview.

## Independent starting assignment

Own Entomatica src/addons/, tests/addons/ and docs/addons/v1/ only. Start with the shared manifest and a synthetic transport simulator. Derive the lifecycle-only projection before delivering to the counter. No live registration or execution. The integration owner alone edits src/addons.rs, CLI routing, existing board code, docs/addons.md and the wiki. Supply proposed entry points and publication-ready examples inside the owned directories.

## Baseline and boundary

At Entomatica 1585d61, src/addons.rs accepts a five-field manifest. The CLI describes capabilities, inspects stdin and previews stored counts under an explicit task.lifecycle grant. Board::open_preview uses a read-only database connection. This does not authenticate packages, launch code, subscribe or retain observations. Keep all three commands working and preserve the counter fixture in docs/counter.json.

The Rust engine owns identity, trust, projection, isolation and audit. VS Code and terminal clients call that same engine. A project, task, agent, editor webview, package and add-on response are all untrusted inputs. The installed host, operating system, user-selected publisher trust store and local consent UI form the trusted boundary. Host compromise and a compromised OS remain outside these guarantees.

**Never forward follow, detail, screen, environment variables, board handles, developer tools, private logs or the user's command line.** Existing feed clients are more privileged than add-ons. Keep model invocation, arbitrary HTML, shell commands, executable checks, board writes, permission prompts from plug-ins and network delivery outside protocol 1.

## A1 · Freeze the public contract

Maintain docs/addons.md in Entomatica as the protocol authority. Produce versioned manifest, package envelope, frame, topic and error schemas under docs/addons/v1. Derive fixtures and wiki examples from the same examples directory. Preserve the manifest keys id, version, protocol, requires and optional. Keep executable identity in a separately signed package inventory covering every byte, launch target, platform and publisher. A manifest alone can never authorize a launch.

Accept one UTF-8 JSON object per LF-delimited frame, at most 65,536 bytes including LF. Reject duplicate keys at every depth, invalid UTF-8, excessive depth above 16, non-integer counters, unknown request fields and out-of-range values. Require request IDs unique among in-flight calls per sender. Bound to 16 simultaneous requests each way. Reserve typed errors for expected failures. Return no untrusted diagnostic strings. Host supplies localized explanations.

| Method and caller | Required inputs | Reply and error behavior |
|---|---|---|
| hello · host | protocol, random session nonce, effective grants | Echo nonce and protocol with approved ID within 5 s. Reject other messages before success. Nonce binds the session. Identity comes from verified launch. |
| subscribe · add-on | unique topics, optional cursor | Return stream ID and all accepted topics atomically. Deny the whole set on one unauthorized topic. |
| snapshot · add-on | one topic, optional page token | Return records, next token or null and cut cursor. Stop at 50 records or frame ceiling, whichever comes first. No historical reconstruction. |
| event · host notification | stream, seq starting at 1, topic, record | One filtered revision. Recheck grant generation immediately before enqueue and write. |
| ack · add-on | stream, highest contiguous processed seq | Return resume cursor. Duplicate last ACK is idempotent. Reject future, backward or foreign sequence. |
| health · host | empty object | Return state enum, accepted count and dropped count within 5 s. Show stale status on timeout. |
| shutdown · host | enumerated reason | Reply with empty object and exit within 2 s. Revoke access first. Kill immediately on lost trust. |

Use invalid_request, unknown_method, unsupported_version, denied, revoked, isolation_unavailable, cursor_expired, overflow and unavailable. Each error has code and retryable. Only transient unavailability permits user-initiated retry without changing configuration. No automatic restart. Maintain an explicit major-version compatibility table. An incompatible host must explain the required version without trying an older less restrictive protocol.

## A2 · Give each grant a narrow meaning

| Topic | Allowed projection | Excluded even if present upstream |
|---|---|---|
| task.lifecycle | Scoped task ID, state and elapsed milliseconds | Titles, scheduling text, path and owner |
| task.shape | Frozen categories, classifier version, role and scoped parent ID | Prompt, excerpts, hashes of content and filenames |
| run.model | Scoped run, recognized requested and served configuration, permission class | Credentials, account labels and custom model strings |
| turn.usage | Scoped run, prompt, turn and call references, counters, durations and provenance | Tool arguments, output and reasoning text |
| task.outcome | Grading state, check counts, intervention class and evidence kind | Test output, private feedback and reviewer identity |

All records share opaque task and event IDs plus positive revision. Generate mappings separately per workspace, add-on and grant epoch. Never issue a global project key. Join only granted fields. A usage-only subscriber sees a run reference without model identity. Freeze the exact extra measurements in specification 03 through schema review before shipping. Unapproved fields stay inside the host.

Use a typed constructor per topic in src/addons/projection.rs. Do not redact a generic serialized Task. In src/addons/grants.rs make the decision a pure function over user activation, trusted workspace, approved package digest, current generation, supported protocol, isolation result and requested topic. Require every predicate. Prove that dropping any prerequisite denies delivery and optional omissions cannot broaden access. Deny unknown states. Keep Kani harnesses adjacent to the decision.

## A3 · Registration, consent and runtime

1. User selects an installed local package outside any project. No workspace search. Verify a pinned trusted publisher signature with an established library, inventory, target and immutable installation. Reject links, traversal, aliased entries and unlisted content. Revalidate the exact bytes at launch. No automatic fetch.
2. Display publisher, version, workspace, fields, example payload, destination, retention, unsupported features and a plain description of stopping. Required topics must all be available. Optional grants default off. Reject activation from tasks, unattended requests and untrusted workspaces.
3. Default to this session only. A saved choice remembers fields without restarting a process. Store outside project control. New digest, publisher, protocol, workspace identity, expiry or field expansion invalidates approval. Keep visibly separate controls for Stop, Revoke and Delete stored measurements.
4. Enforce one host owner per workspace and package across editor windows. A second client attaches to status. If the owner dies close all pipes, terminate the child and report interrupted coverage. Never infer consent from an open panel.
5. Use states absent → inspected → verified → approved → starting → active → stopped. Any running state can become revoked or faulted. Re-entry requires explicit activation. On revocation increment grant generation, close data channels, cancel in-flight writes, invalidate cursors, terminate descendants and clear buffers. Explain that already delivered data cannot be recalled.

### Platform acceptance matrix

| Target | Proposed implementation to evaluate | Evidence needed before enablement |
|---|---|---|
| Linux x86-64 | Separate user, mount, PID and network namespaces where supported. Minimal read-only executable image, no new privileges, Landlock filesystem policy, syscall allowlist and process/resource controls. | Detect supported ABI and required rights. Pass disposable file, socket, process, inherited descriptor, private scratch and parent-death cases. Refuse missing controls. |
| Windows x64 native | Evaluate AppContainer without network capabilities, explicit inherited handle list, restricted filesystem access and a kill-on-close Job Object with one process. | Prove isolation from workspace, profile, credential stores, other desktop processes, network and unrelated named pipes. Account for resources accessible to packaged applications. Disable if any guarantee fails. |
| Windows with Linux-only payload | Keep manual sanitized export available. | No hosted WSL launch until a separately reviewed broker demonstrates equivalent isolation on both sides. |

Use anonymous pipes, no shell or inherited PATH. Start with 128 MiB memory, 8 MiB private scratch and one process as **proposed containment settings**, unrelated to model spending. Measure against the counter and Ento-zon fixtures. Bound CPU and wall time on nonresponsive children. Hide raw stderr from the audit log. Make failures visible by code. Evaluate platform controls together using the [https://docs.kernel.org/userspace-api/landlock.html](https://docs.kernel.org/userspace-api/landlock.html), [https://www.kernel.org/doc/html/latest/userspace-api/seccomp_filter.html](https://www.kernel.org/doc/html/latest/userspace-api/seccomp_filter.html) and [https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) references.

## A4 · Stream consistency and loss

Serialize commit order through a per-workspace dispatcher. Acquire a snapshot cut and retain subsequent changes before paging. Bind a cursor to a single topic set, grant generation, installation and cut. Snapshot cursors resume only the same topic set. For several topics, open separate single-topic snapshots or subscribe live first and reconcile by event ID. Do not claim atomic joins across independent cuts.

Hold at most 256 unacknowledged frames per stream and 16 MiB total per add-on, whichever fills first. Limit to five streams. Never block a board transaction. On overflow end the affected stream, invalidate its cursor and count missed coverage. Within the live host epoch replay unacknowledged events after a disconnect. On restart without retained history return cursor_expired. Mark a gap even after successful resnapshot. Keep the board usable during all failures.

## A5 · Deliver and support

- Add user-only CLI verbs for verify, grants, start, status, stop, revoke and purge. Describe returns the implemented subset. Status includes effective topics, isolation backend, delivery lag, gaps, version and last stop reason. Shared Settings and terminal actions use the same responses.
- Record local audit entries for approvals, launches, field changes, drop counts, stops and erasure. Keep categorical fields only. Default to memory. Show retention before enabling persistent audit.
- Wiki pages must show current versus proposed commands, manifest tutorial, grant matrix, frame limits, request and reply for every method, cursor recovery, platform support, uninstall, migration and a no-network counter walkthrough. Publish examples only for tested releases.
- Release independently by platform after fixtures demonstrate one allowed payload, zero withheld fields, a rejected stale grant, loss disclosure, replay without double count, clean stop and continued board use after failure. Archive schema version, sanitized transcripts and platform results. Roll back by disabling executable activation while retaining the existing preview and revocation commands.
