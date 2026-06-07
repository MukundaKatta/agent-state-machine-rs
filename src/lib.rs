/*!
`agent-state-machine`: a generic, labeled finite state machine for agent control flows.

Define states and allowed transitions, then drive the FSM with events. Unlike
`agent-conversation-state`, which has a fixed `Phase` enum, this crate lets you define
your own states as strings and declare transitions at runtime.

# Quick start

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

# Introspection

You can inspect the machine without mutating it:

```rust
use agent_state_machine::StateMachine;

let mut sm = StateMachine::new("idle");
sm.add_transition("idle", "start", "running");

assert!(sm.can("start"));
assert!(!sm.can("stop"));
assert_eq!(sm.available_events(), vec!["start"]);
assert_eq!(sm.reachable_states(), vec!["running"]);
```

# Determinism

A state machine is deterministic when no `(from, event)` pair maps to more than one
target state. [`StateMachine::add_transition`] does not enforce this; if you register
two conflicting rules the first one registered wins. Use
[`StateMachine::try_add_transition`] to reject conflicting rules up front, or
[`StateMachine::is_deterministic`] to audit a machine after the fact.
*/

#![forbid(unsafe_code)]
#![warn(missing_debug_implementations)]

use serde_json::Value;
use std::collections::HashMap;
use std::collections::HashSet;

/// Error returned when an event does not match any registered rule for the current state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionError {
    /// The state the machine was in when the event was applied.
    pub from: String,
    /// The event that had no matching transition.
    pub event: String,
}

impl std::fmt::Display for TransitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no transition from '{}' on '{}'", self.from, self.event)
    }
}

impl std::error::Error for TransitionError {}

/// Error returned by [`StateMachine::try_add_transition`] when a conflicting rule
/// already exists for the same `(from, event)` pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictError {
    /// The source state of the conflicting rule.
    pub from: String,
    /// The event of the conflicting rule.
    pub event: String,
    /// The target state already registered for `(from, event)`.
    pub existing_to: String,
    /// The target state that was rejected.
    pub attempted_to: String,
}

impl std::fmt::Display for ConflictError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "conflicting transition from '{}' on '{}': already maps to '{}', cannot also map to '{}'",
            self.from, self.event, self.existing_to, self.attempted_to
        )
    }
}

impl std::error::Error for ConflictError {}

/// A transition rule: `(from, event) -> to`.
#[derive(Debug, Clone)]
struct Rule {
    from: String,
    event: String,
    to: String,
}

/// A generic, string-labeled finite state machine.
///
/// See the [crate-level documentation](crate) for an overview and examples.
#[derive(Debug, Clone)]
pub struct StateMachine {
    current: String,
    rules: Vec<Rule>,
    history: Vec<(String, String)>, // (event, to_state)
    terminal_states: Vec<String>,
    context: HashMap<String, Value>,
}

impl StateMachine {
    /// Create a new machine starting in `initial`.
    pub fn new(initial: impl Into<String>) -> Self {
        Self {
            current: initial.into(),
            rules: Vec::new(),
            history: Vec::new(),
            terminal_states: Vec::new(),
            context: HashMap::new(),
        }
    }

    /// Register a transition: `(from, event) -> to`.
    ///
    /// This does not check for conflicting rules. If two rules share the same
    /// `(from, event)`, the first one registered takes precedence when
    /// [`transition`](Self::transition) is called. Use
    /// [`try_add_transition`](Self::try_add_transition) if you want conflicts rejected.
    pub fn add_transition(
        &mut self,
        from: impl Into<String>,
        event: impl Into<String>,
        to: impl Into<String>,
    ) {
        self.rules.push(Rule {
            from: from.into(),
            event: event.into(),
            to: to.into(),
        });
    }

    /// Register a transition, returning an error if a rule for the same
    /// `(from, event)` already maps to a *different* target state.
    ///
    /// Re-registering an identical rule (same `to`) is a no-op and succeeds.
    pub fn try_add_transition(
        &mut self,
        from: impl Into<String>,
        event: impl Into<String>,
        to: impl Into<String>,
    ) -> Result<(), ConflictError> {
        let from = from.into();
        let event = event.into();
        let to = to.into();

        if let Some(existing) = self
            .rules
            .iter()
            .find(|r| r.from == from && r.event == event)
        {
            if existing.to != to {
                return Err(ConflictError {
                    from,
                    event,
                    existing_to: existing.to.clone(),
                    attempted_to: to,
                });
            }
            // Identical rule already present; nothing to do.
            return Ok(());
        }

        self.rules.push(Rule { from, event, to });
        Ok(())
    }

    /// Mark a state as terminal (no further transitions expected).
    pub fn mark_terminal(&mut self, state: impl Into<String>) {
        self.terminal_states.push(state.into());
    }

    /// Apply an event. Returns the new state, or [`TransitionError`] if no rule matches.
    pub fn transition(&mut self, event: impl Into<String>) -> Result<&str, TransitionError> {
        let event = event.into();
        let from = self.current.clone();
        if let Some(rule) = self
            .rules
            .iter()
            .find(|r| r.from == from && r.event == event)
        {
            let to = rule.to.clone();
            self.history.push((event, to.clone()));
            self.current = to;
            Ok(&self.current)
        } else {
            Err(TransitionError { from, event })
        }
    }

    /// The current state.
    pub fn current(&self) -> &str {
        &self.current
    }

    /// Whether the current state is marked terminal.
    pub fn is_terminal(&self) -> bool {
        self.terminal_states.contains(&self.current)
    }

    /// Whether `event` would be accepted from the current state, without applying it.
    pub fn can(&self, event: &str) -> bool {
        self.rules
            .iter()
            .any(|r| r.from == self.current && r.event == event)
    }

    /// The target state `event` would move to from the current state, if any.
    ///
    /// This does not mutate the machine.
    pub fn peek(&self, event: &str) -> Option<&str> {
        self.rules
            .iter()
            .find(|r| r.from == self.current && r.event == event)
            .map(|r| r.to.as_str())
    }

    /// Events available from the current state.
    ///
    /// The result may contain duplicates if multiple rules share an event; use
    /// [`available_events_unique`](Self::available_events_unique) to deduplicate.
    pub fn available_events(&self) -> Vec<&str> {
        self.rules
            .iter()
            .filter(|r| r.from == self.current)
            .map(|r| r.event.as_str())
            .collect()
    }

    /// Distinct events available from the current state, sorted for stable output.
    pub fn available_events_unique(&self) -> Vec<&str> {
        let mut events: Vec<&str> = self
            .rules
            .iter()
            .filter(|r| r.from == self.current)
            .map(|r| r.event.as_str())
            .collect();
        events.sort_unstable();
        events.dedup();
        events
    }

    /// States reachable from the current state in one transition.
    pub fn reachable_states(&self) -> Vec<&str> {
        self.rules
            .iter()
            .filter(|r| r.from == self.current)
            .map(|r| r.to.as_str())
            .collect()
    }

    /// Every distinct state mentioned by the machine (initial, all `from`s and all `to`s),
    /// sorted for stable output.
    pub fn states(&self) -> Vec<&str> {
        let mut set: HashSet<&str> = HashSet::new();
        set.insert(self.current.as_str());
        for r in &self.rules {
            set.insert(r.from.as_str());
            set.insert(r.to.as_str());
        }
        let mut states: Vec<&str> = set.into_iter().collect();
        states.sort_unstable();
        states
    }

    /// Whether the machine is deterministic, i.e. no `(from, event)` pair maps to
    /// more than one distinct target state.
    pub fn is_deterministic(&self) -> bool {
        let mut seen: HashMap<(&str, &str), &str> = HashMap::new();
        for r in &self.rules {
            let key = (r.from.as_str(), r.event.as_str());
            match seen.get(&key) {
                Some(&to) if to != r.to => return false,
                _ => {
                    seen.insert(key, r.to.as_str());
                }
            }
        }
        true
    }

    /// The ordered history of `(event, resulting_state)` pairs applied so far.
    pub fn history(&self) -> &[(String, String)] {
        &self.history
    }

    /// The number of transitions applied since creation or the last [`reset_to`](Self::reset_to).
    pub fn transition_count(&self) -> usize {
        self.history.len()
    }

    /// Store an arbitrary JSON value in the per-run context under `key`.
    pub fn set_ctx(&mut self, key: impl Into<String>, value: Value) {
        self.context.insert(key.into(), value);
    }

    /// Read a value previously stored with [`set_ctx`](Self::set_ctx).
    pub fn get_ctx(&self, key: &str) -> Option<&Value> {
        self.context.get(key)
    }

    /// Remove and return a context value, if present.
    pub fn remove_ctx(&mut self, key: &str) -> Option<Value> {
        self.context.remove(key)
    }

    /// Reset the machine to `state`, clearing history and context.
    ///
    /// Registered transition rules and terminal markers are preserved.
    pub fn reset_to(&mut self, state: impl Into<String>) {
        self.current = state.into();
        self.history.clear();
        self.context.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn traffic_light() -> StateMachine {
        let mut sm = StateMachine::new("red");
        sm.add_transition("red", "go", "green");
        sm.add_transition("green", "slow", "yellow");
        sm.add_transition("yellow", "stop", "red");
        sm
    }

    #[test]
    fn initial_state() {
        assert_eq!(traffic_light().current(), "red");
    }

    #[test]
    fn valid_transition() {
        let mut sm = traffic_light();
        sm.transition("go").unwrap();
        assert_eq!(sm.current(), "green");
    }

    #[test]
    fn chained_transitions() {
        let mut sm = traffic_light();
        sm.transition("go").unwrap();
        sm.transition("slow").unwrap();
        sm.transition("stop").unwrap();
        assert_eq!(sm.current(), "red");
    }

    #[test]
    fn invalid_transition_returns_err() {
        let mut sm = traffic_light();
        assert!(sm.transition("stop").is_err());
    }

    #[test]
    fn invalid_transition_does_not_change_state() {
        let mut sm = traffic_light();
        let _ = sm.transition("nope");
        assert_eq!(sm.current(), "red");
        assert_eq!(sm.transition_count(), 0);
    }

    #[test]
    fn history_tracked() {
        let mut sm = traffic_light();
        sm.transition("go").unwrap();
        assert_eq!(sm.transition_count(), 1);
        assert_eq!(sm.history(), &[("go".to_string(), "green".to_string())][..]);
    }

    #[test]
    fn available_events() {
        let sm = traffic_light();
        assert_eq!(sm.available_events(), vec!["go"]);
    }

    #[test]
    fn reachable_states() {
        let sm = traffic_light();
        assert_eq!(sm.reachable_states(), vec!["green"]);
    }

    #[test]
    fn terminal_state() {
        let mut sm = StateMachine::new("start");
        sm.add_transition("start", "finish", "done");
        sm.mark_terminal("done");
        sm.transition("finish").unwrap();
        assert!(sm.is_terminal());
    }

    #[test]
    fn not_terminal_by_default() {
        let sm = traffic_light();
        assert!(!sm.is_terminal());
    }

    #[test]
    fn context_store() {
        let mut sm = StateMachine::new("start");
        sm.set_ctx("attempt", json!(1));
        assert_eq!(sm.get_ctx("attempt"), Some(&json!(1)));
    }

    #[test]
    fn remove_ctx_returns_value() {
        let mut sm = StateMachine::new("start");
        sm.set_ctx("attempt", json!(2));
        assert_eq!(sm.remove_ctx("attempt"), Some(json!(2)));
        assert_eq!(sm.get_ctx("attempt"), None);
        assert_eq!(sm.remove_ctx("missing"), None);
    }

    #[test]
    fn reset_to_clears_history() {
        let mut sm = traffic_light();
        sm.transition("go").unwrap();
        sm.reset_to("red");
        assert_eq!(sm.current(), "red");
        assert_eq!(sm.transition_count(), 0);
    }

    #[test]
    fn reset_to_preserves_rules() {
        let mut sm = traffic_light();
        sm.transition("go").unwrap();
        sm.reset_to("red");
        // Rules survive a reset, so we can drive the machine again.
        sm.transition("go").unwrap();
        assert_eq!(sm.current(), "green");
    }

    #[test]
    fn error_has_details() {
        let mut sm = traffic_light();
        let err = sm.transition("wrong").unwrap_err();
        assert_eq!(err.from, "red");
        assert_eq!(err.event, "wrong");
    }

    #[test]
    fn error_implements_std_error() {
        let mut sm = traffic_light();
        let err = sm.transition("wrong").unwrap_err();
        let _: &dyn std::error::Error = &err;
        assert!(err.to_string().contains("no transition"));
    }

    #[test]
    fn can_checks_without_mutating() {
        let sm = traffic_light();
        assert!(sm.can("go"));
        assert!(!sm.can("stop"));
        // can() is non-mutating.
        assert_eq!(sm.current(), "red");
    }

    #[test]
    fn peek_returns_target_without_mutating() {
        let sm = traffic_light();
        assert_eq!(sm.peek("go"), Some("green"));
        assert_eq!(sm.peek("stop"), None);
        assert_eq!(sm.current(), "red");
    }

    #[test]
    fn available_events_unique_dedups_and_sorts() {
        let mut sm = StateMachine::new("s");
        sm.add_transition("s", "b", "x");
        sm.add_transition("s", "a", "y");
        sm.add_transition("s", "a", "z"); // duplicate event "a"
        assert_eq!(sm.available_events_unique(), vec!["a", "b"]);
    }

    #[test]
    fn states_lists_all_distinct_states_sorted() {
        let sm = traffic_light();
        assert_eq!(sm.states(), vec!["green", "red", "yellow"]);
    }

    #[test]
    fn states_includes_unreachable_initial_state() {
        let sm = StateMachine::new("lonely");
        assert_eq!(sm.states(), vec!["lonely"]);
    }

    #[test]
    fn try_add_transition_accepts_new_rule() {
        let mut sm = StateMachine::new("a");
        assert!(sm.try_add_transition("a", "go", "b").is_ok());
        sm.transition("go").unwrap();
        assert_eq!(sm.current(), "b");
    }

    #[test]
    fn try_add_transition_is_idempotent_for_identical_rule() {
        let mut sm = StateMachine::new("a");
        sm.try_add_transition("a", "go", "b").unwrap();
        // Same rule again: allowed and does not duplicate.
        sm.try_add_transition("a", "go", "b").unwrap();
        assert_eq!(sm.available_events(), vec!["go"]);
    }

    #[test]
    fn try_add_transition_rejects_conflict() {
        let mut sm = StateMachine::new("a");
        sm.try_add_transition("a", "go", "b").unwrap();
        let err = sm.try_add_transition("a", "go", "c").unwrap_err();
        assert_eq!(err.from, "a");
        assert_eq!(err.event, "go");
        assert_eq!(err.existing_to, "b");
        assert_eq!(err.attempted_to, "c");
    }

    #[test]
    fn is_deterministic_true_for_clean_machine() {
        assert!(traffic_light().is_deterministic());
    }

    #[test]
    fn is_deterministic_false_with_conflicting_rules() {
        let mut sm = StateMachine::new("a");
        sm.add_transition("a", "go", "b");
        sm.add_transition("a", "go", "c"); // conflict added via the unchecked API
        assert!(!sm.is_deterministic());
    }

    #[test]
    fn first_rule_wins_on_conflict() {
        // Documents the documented precedence: first registered rule wins.
        let mut sm = StateMachine::new("a");
        sm.add_transition("a", "go", "b");
        sm.add_transition("a", "go", "c");
        sm.transition("go").unwrap();
        assert_eq!(sm.current(), "b");
    }

    #[test]
    fn clone_is_independent() {
        let mut sm = traffic_light();
        let mut clone = sm.clone();
        sm.transition("go").unwrap();
        // Mutating the original must not affect the clone.
        assert_eq!(clone.current(), "red");
        clone.transition("go").unwrap();
        assert_eq!(clone.current(), "green");
    }
}
