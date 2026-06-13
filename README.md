# agent-state-machine

A generic, labeled finite state machine (FSM) for AI agent control flows, written in Rust.

Define your own states as plain strings, declare the allowed transitions between them, then drive the machine with events. Unlike approaches that hard-code a fixed phase enum, `agent-state-machine` lets you describe whatever control flow your agent needs at runtime.

## Features

- **String-labeled states** — no enum to maintain; states and events are arbitrary strings.
- **Explicit transition rules** — register `(from, event) -> to` rules and the machine rejects anything undeclared.
- **Transition history** — every applied event and resulting state is recorded.
- **Terminal states** — mark states as terminal and query whether the machine has finished.
- **Introspection** — list the events available and the states reachable from the current state.
- **Per-run context** — attach arbitrary `serde_json::Value` data to the machine (e.g. retry counters, scratch data).
- **Typed errors** — invalid transitions return a `TransitionError` carrying the offending `from` state and `event`.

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

### Terminal states and introspection

```rust
use agent_state_machine::StateMachine;

let mut sm = StateMachine::new("start");
sm.add_transition("start", "finish", "done");
sm.mark_terminal("done");

// Inspect what is possible from the current state.
assert_eq!(sm.available_events(), vec!["finish"]);
assert_eq!(sm.reachable_states(), vec!["done"]);

sm.transition("finish").unwrap();
assert!(sm.is_terminal());
```

### Attaching context

```rust
use agent_state_machine::StateMachine;
use serde_json::json;

let mut sm = StateMachine::new("start");
sm.set_ctx("attempt", json!(1));
assert_eq!(sm.get_ctx("attempt"), Some(&json!(1)));
```

### Handling invalid transitions

```rust
use agent_state_machine::StateMachine;

let mut sm = StateMachine::new("red");
sm.add_transition("red", "go", "green");

let err = sm.transition("stop").unwrap_err();
assert_eq!(err.from, "red");
assert_eq!(err.event, "stop");
```

## API overview

| Method | Description |
| --- | --- |
| `StateMachine::new(initial)` | Create a machine in the given initial state. |
| `add_transition(from, event, to)` | Register a `(from, event) -> to` rule. |
| `mark_terminal(state)` | Mark a state as terminal. |
| `transition(event)` | Apply an event; returns the new state or `TransitionError`. |
| `current()` | Current state label. |
| `is_terminal()` | Whether the current state is terminal. |
| `available_events()` | Events valid from the current state. |
| `reachable_states()` | States reachable from the current state. |
| `history()` | Slice of `(event, to_state)` pairs applied so far. |
| `transition_count()` | Number of transitions applied. |
| `set_ctx(key, value)` / `get_ctx(key)` | Store / read JSON context values. |
| `reset_to(state)` | Reset current state and clear history + context. |

## Tech stack

- **Language:** Rust (edition 2021)
- **Dependencies:** [`serde_json`](https://crates.io/crates/serde_json) for context values

## Development

Build and test the crate with Cargo:

```sh
cargo build
cargo test
```

## License

Licensed under the MIT License.
