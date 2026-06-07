# agent-state-machine

[![CI](https://github.com/MukundaKatta/agent-state-machine-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/MukundaKatta/agent-state-machine-rs/actions/workflows/ci.yml)

A generic, labeled finite state machine (FSM) for AI agent control flows, written in Rust.

Define your own states as plain strings, declare the allowed transitions between them,
then drive the machine with events. Unlike approaches that hard-code a fixed phase enum,
`agent-state-machine` lets you describe whatever control flow your agent needs at runtime.

## Features

- **String-labeled states** — no enum to maintain; states and events are arbitrary strings.
- **Explicit transition rules** — register `(from, event) -> to` rules; the machine rejects anything undeclared.
- **Non-mutating introspection** — check `can(event)`, `peek(event)`, list `available_events()` / `reachable_states()`, and enumerate every `states()` in the graph without changing the machine.
- **Transition history** — every applied event and resulting state is recorded.
- **Terminal states** — mark states as terminal and query whether the machine has finished.
- **Per-run context** — attach arbitrary `serde_json::Value` data (e.g. retry counters, scratch data).
- **Determinism helpers** — `try_add_transition` rejects conflicting wiring up front; `is_deterministic()` audits an existing machine.
- **Typed errors** — invalid transitions return a `TransitionError`; conflicting rules return a `ConflictError`. Both implement `std::error::Error`.

## Installation

Add the crate to your `Cargo.toml`:

```toml
[dependencies]
agent-state-machine = { git = "https://github.com/MukundaKatta/agent-state-machine-rs" }
```

## Usage

```rust
use agent_state_machine::StateMachine;

let mut sm = StateMachine::new("idle");
sm.add_transition("idle", "start", "running");
sm.add_transition("running", "finish", "done");
sm.add_transition("running", "error", "failed");

sm.transition("start").unwrap();
assert_eq!(sm.current(), "running");

sm.transition("finish").unwrap();
assert_eq!(sm.current(), "done");
```

### Inspecting without mutating

```rust
use agent_state_machine::StateMachine;

let mut sm = StateMachine::new("idle");
sm.add_transition("idle", "start", "running");

assert!(sm.can("start"));            // would "start" be accepted?
assert!(!sm.can("stop"));
assert_eq!(sm.peek("start"), Some("running")); // where would it land?
assert_eq!(sm.available_events(), vec!["start"]);
assert_eq!(sm.reachable_states(), vec!["running"]);
```

### Terminal states

```rust
use agent_state_machine::StateMachine;

let mut sm = StateMachine::new("start");
sm.add_transition("start", "finish", "done");
sm.mark_terminal("done");

sm.transition("finish").unwrap();
assert!(sm.is_terminal());
```

### Guarding against conflicting wiring

`add_transition` is unchecked: if you register two rules for the same `(from, event)`,
the first one wins. When you want that treated as an error instead, use
`try_add_transition`:

```rust
use agent_state_machine::StateMachine;

let mut sm = StateMachine::new("idle");
sm.try_add_transition("idle", "start", "planning").unwrap();

// Wiring the same trigger to a different state is rejected.
let err = sm.try_add_transition("idle", "start", "acting").unwrap_err();
assert_eq!(err.existing_to, "planning");
assert_eq!(err.attempted_to, "acting");
```

### Per-run context

```rust
use agent_state_machine::StateMachine;
use serde_json::json;

let mut sm = StateMachine::new("acting");
sm.set_ctx("attempts", json!(1));
assert_eq!(sm.get_ctx("attempts"), Some(&json!(1)));
assert_eq!(sm.remove_ctx("attempts"), Some(json!(1)));
```

## API overview

| Method | Purpose |
| --- | --- |
| `new(initial)` | Create a machine in the given start state. |
| `add_transition(from, event, to)` | Register a rule (unchecked). |
| `try_add_transition(from, event, to)` | Register a rule, erroring on a conflicting `(from, event)`. |
| `mark_terminal(state)` | Mark a state as terminal. |
| `transition(event)` | Apply an event; `Ok(new_state)` or `Err(TransitionError)`. |
| `current()` | The current state. |
| `is_terminal()` | Whether the current state is terminal. |
| `can(event)` / `peek(event)` | Non-mutating checks for an event from the current state. |
| `available_events()` / `available_events_unique()` | Events leaving the current state. |
| `reachable_states()` | States reachable in one step from the current state. |
| `states()` | Every distinct state in the graph (sorted). |
| `is_deterministic()` | Whether any `(from, event)` maps to more than one target. |
| `history()` / `transition_count()` | Applied `(event, state)` pairs and their count. |
| `set_ctx` / `get_ctx` / `remove_ctx` | Per-run JSON context. |
| `reset_to(state)` | Reset state, clearing history and context (rules are preserved). |

## Development

```sh
cargo build
cargo test          # unit + integration + doc tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

CI runs the same checks on every push and pull request — see
[`.github/workflows/ci.yml`](.github/workflows/ci.yml).

## License

Licensed under the [MIT License](Cargo.toml).
