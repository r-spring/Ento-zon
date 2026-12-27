# Toolchain proposal

Rattle is pinned at [anthropics/rattle@3237c149](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56), its first and only commit when this was rechecked on 2026-12-26. The project has published no binary, calls itself a research preview, and warns against using it for deployment. It targets x86-64 Linux alone.

## Two routes from source to a program

| | Stage 0 (used here) | The full compiler |
|---|---|---|
| What it needs | AnTT, Bash and the GNU tools | A bootstrap from source |
| Documented cost | AnTT builds in about 15 minutes with 9 GiB. A program on `core` alone takes "a few minutes". | 4 to 6 hours on 12 cores with 32 GiB |
| Measured on a rented machine with 32 threads | AnTT 4 minutes, the engine 8 minutes with 12 jobs of up to 3.9 GB | About 3 hours 25 minutes to its second stage, the first that is whole, while other jobs shared the machine. Then the engine took 8 to 10 seconds without proofs. The first proof took 13 minutes, after 7 for the contracts of Rattle's library, which are kept. A proof of changed source took a minute and a half on the same machine. |
| Fits a free GitHub runner (4 cores, 16 GB, 6 hours) | It should: three jobs fit in memory, and would take about 35 minutes. Not tried. | No |
| Checks borrows and types as the language defines them | No | Yes |
| Proves contracts and memory safety of our code | **No** | Memory safety: yes, and it needed no proof of ours. Contracts: yes, with proofs that we would write. |
| Proves that the machine code matches the compiled form (MIR) | Yes, if that form never faults | Yes |

Stage 0 is the only route that a free runner can take today, and what it builds is **unproved**: its safety rests on the run-time checks in `src/`, on review and on tests. `ci/prove.sh` makes the proved build. It needs a machine with 32 GiB, and Rattle's own compiler.

`std` is left out on purpose. Resolving its names takes 17 GB. The engine uses `core` and a crate of its own that declares `read`, `write`, `openat` and `fstat`. That crate is named `os`, because Rattle lets only `core`, `alloc`, `os` and `std` declare a system call and goes by the name alone. Rattle's own test samples do the same with a small crate named `std`. The full compiler also needs `--library-crates core,os`.

Both of its builds set the table space to 16 MiB. The default reserves 256 MiB of addresses, which is more than Entomatica allows an add-on, and the program would crash as it starts.

## Exact parts

| Part | Pin | Licence |
|---|---|---|
| Rattle source, with `core`, the stage 0 scripts and the runtime | the commit above, checked after the fetch | Apache-2.0 |
| AnTT, the proof checker that stage 0 runs in | the same commit, `cargo build --locked` | Apache-2.0, and its crates' own licences |
| Rust, to build AnTT | `nightly-2026-08-15`, from AnTT's `rust-toolchain.toml` | MIT or Apache-2.0 |
| Runner | `ubuntu-24.04`, with `gawk`, `jq` and `time` from its packages | |
| Actions | `checkout`, `cache` and `upload-artifact`, each by commit | MIT |

`ci/rattle-paths` lists the folders that are fetched, about 129 MB of the repository's 650. The runner image and its packages aren't pinned to a digest, so a build is repeatable in its inputs and not yet proved identical in its bytes.

## Reproducing it

On a disposable x86-64 Linux machine, never on a workstation:

```sh
engine/ci/build.sh antt      # fetches the pin, builds the checker
engine/ci/build.sh model     # checks the proofs in engine/model
engine/ci/build.sh engine    # compiles the engine and runs its tests
```

`ci/engine.yml` runs these as three jobs, with read-only permission and no secrets. The last two run side by side. With Rattle's own compiler, `ci/build.sh full` builds the same source and `ci/prove.sh` tries to prove it safe.

The scripts in `ci/rented/` do all of this on a machine that is rented by the second. It takes its jobs from a storage bucket, accepts no connection, deletes itself when they end, and is deleted by Google's own timer if that fails.

## What has to be trusted

1. **The front end.** Stage 0's translation from source to MIR is a best effort, and its own documentation lists known faults. It checks no borrows, no contracts and no missing match arms.
2. **Our source, in an unproved build.** There an index out of bounds or an overflow is undefined, so `src/bytes.rt` checks every read by index, sums go through `src/accounting.rt`, and all `unsafe` code is in `os/lib.rt`.
3. **The backend's theorem** and the models of x86 and Linux that it is about. AnTT checks its proof in every build.
4. **AnTT**, with its kernel, elaborator and cache, and the Rust toolchain that builds it. AnTT documents open holes.
5. **The host.** Pipes, consent, isolation and package identity belong to lane 01. The engine assumes none of them.

## Licences

Running the toolchain in CI distributes nothing. An executable contains parts of `core` and of the runtime, so a release has to ship Rattle's `LICENSE`, the notices that apply, and the licences of the third-party files in `core` that it uses. Whether the engine itself is GPL-3.0-only like Entomatica, or something else, is the integration owner's decision: this repository has no licence file yet. **No package may be signed before both are settled.**
