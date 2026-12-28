# cache-sim

A cache simulator in Rust for exploring hardware security, specifically cache timing side channels.

## Goals

1. Simulate different cache organizations (direct-mapped first, then others such as set-associative).
2. Explore the timing side channels that arise, and how cache structure affects security.
3. Drive the simulation with a real RV32I program running on the user's own CPU core
   (a separate project, written in Verilog).

## How to work with the user

- **Write code, and talk it through.** The user wants to understand the implementation, so explain
  the design and the reasons behind it, not only the result.
- **Check understanding.** When a concept matters to the code, or the user asks to go deeper, ask
  questions and let them answer before giving the answer.
- **Track the user's own edits.** The user may change code between or during sessions. Read the
  current source before editing it, never overwrite their changes, and record notable ones in the
  session log. If the intent of a change is unclear, ask.
- **Code style.** Readable, self-descriptive names. Comments where they are needed, mainly to
  explain why.

## Session routine

- **Session summary:** when the user says the session is ending, tell them what was covered and
  what progress was made. If they seem to be wrapping up without saying so (thanks, goodbye,
  stopping for now), remind them and offer the summary.

- **Start:** read this file and the source. Compare the source with "Current state" below; any
  difference is probably the user's own work. Use `git diff` / `git log` if git is available.
- **End, or after a meaningful change:** update "Current state", "Known issues", "Concepts" and the
  session log.

## CPU core (separate project)

Repository: https://github.com/mkflan/rv32i-core

**Read-only: never change anything in the CPU project unless the user explicitly says to.**

RV32I in Verilog. Working towards a functional single-cycle core, with a 5-stage pipeline planned
later.

Snapshot of `master` at `a65fbf1` (2026-12-23), read on 2026-12-27. Re-check before relying on it.

- Present: `src/alu.v`, `src/regfile.v`, `src/immgen.v`, testbenches in `tb/`, and a Makefile using
  Icarus Verilog (`make testbench MODULE=alu`).
- Not yet present: decoder, control, branch comparison, PC/fetch, instruction and data memory,
  top-level core, CSRs or cycle counter. So there is no memory interface to trace yet.
- The repo has its own `CLAUDE.md`, not yet read.

## Current state (2026-12-28)

All code is in `src/main.rs`.

- Constants: 4 sets, 16-byte lines, 32-bit addresses (4 offset, 2 index, 26 tag bits).
- `MemoryAddress`: newtype over `u32` with offset, index and tag extraction.
- `CacheLine`: `valid`, `tag`, 16 bytes of `data`.
- `Cache { lines, stats }` (not `Copy`, on purpose): direct-mapped. `search_cache(&self)` checks
  `valid` and tag; `fill_line(&mut self)` installs a tag and returns the evicted tag;
  `access(&mut self)` does lookup + fill-on-miss + counting, returning `AccessOutcome`
  (`Hit` / `Miss { evicted_tag }`). `CacheStats` holds hits/misses and `hit_rate()`.
- No memory model: `data` is never written.
- `main`: replays a hard-coded address trace and prints each outcome and the totals (the
  address-decoding demo is still commented out).
- Tests (`#[cfg(test)]`): field extraction, empty cache never hits, same-line hit, conflict eviction.
- Not yet present: a timing model, trace file input, a memory model.

Dependency: `rand` 0.10.2. Rust edition 2024.

## Known issues (not yet fixed)

- `#![allow(unused)]` hides warnings; `std::ops::Deref` is imported but unused.
- Nothing has been compiled or tested since 2026-12-28's changes (cargo blocked; see Environment).

## Environment

- The user may work across several environments, so avoid machine-specific paths and commands.
  Currently Windows 11 (PowerShell), with WSL installed.
- The user will make sure Git and the Rust toolchain are installed on each system.
- On 2026-12-28, `git` works in Claude's shell; `cargo` is on PATH but blocked by Windows
  Application Control (os error 4551). Code has not been built or run by Claude.

## Open questions

- What format should the memory access trace have? The plan is for the Verilog testbench to log
  accesses (the user still has to add this) and for the simulator to replay them.
- Trace replay is one-way: the program on the core never sees the simulated hit/miss latency. Is
  analysis inside the simulator enough, or should an attacker program eventually measure time
  itself (which needs the cache modelled in the core or co-simulation)?
- How will an attacker program measure time? The cycle counter (`rdcycle`) is not part of base
  RV32I in current specs (it is in the Zicntr extension).

## Concepts

Record what the user has shown they understand, and what to revisit.

- Address decomposition: understands the index sits above the offset bits, so the shift is
  `OFFSET_BITS` (fixed `extract_index` themselves). Slip: called index `0b11` "set 4"; sets are
  0-indexed, so it is set 3.
- Valid bit: understands a zeroed tag is a legitimate tag, so a tag match alone can falsely hit on
  an empty line; fixed `search_cache` themselves to require `valid`.
- Borrowing: saw that by-value `self` on a `Copy` type mutates a throwaway copy. First suggested
  `&self` for mutation; corrected to `&mut self`, and then reasoned correctly that `access` needs
  `&mut self` (it must cover the miss path).
- Hits, misses and evictions: after a few tries, correctly traced all nine accesses of the demo
  trace by writing out tag/index/offset in binary. Earlier slips: treating the incoming tag as the
  evicted one, and assuming a block loaded earlier is still present. Writing it out works well.

## Session log

- **2026-12-27:** Reviewed the starter code, created this file, set working preferences and read
  the CPU repo. No source changes. Discussed trace replay versus putting the cache in the core's
  execution loop (leaning towards replay first).
  - **Next:** install Git and Rust; the user answers the `extract_index` and `valid` bit
    questions (both still open); then fix both bugs, add line filling with hit/miss reporting, and
    write tests.
- **2026-12-28:** Walked through the two open questions; the user fixed `extract_index` and the
  `valid` check in `search_cache` themselves (reviewed via `git diff`, both correct). `cargo` is
  now on PATH but blocked by Windows Application Control (os error 4551), so still unbuilt.
  Then Claude added `AccessOutcome`, `CacheStats`, `fill_line`, `access`, a hard-coded trace demo
  in `main` and four tests; dropped `Copy` from `Cache`. Unbuilt. The user extended the demo trace
  with `0x50` and `0x08` and predicted its full output by hand.
  Session ended with the changes uncommitted.
  - **Next:** get `cargo` working (unblock it, or install Rust in WSL), then run `cargo test` and
    `cargo run` and compare with the user's hand trace (2 hits, 7 misses). Then add a timing model
    (e.g. hit = 1 cycle, miss = 100) and a small Prime+Probe experiment. Trace format still open.
  - **Questions left with the user:** after Prime+Probe over all 4 sets, only set 2 is slow: what
    does the attacker learn about the victim's address, and which of tag/index/offset stay hidden?
