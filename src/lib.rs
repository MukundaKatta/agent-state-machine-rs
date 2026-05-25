/*!
agent-state-machine: generic labeled state machine for agent control flows.

Define states and allowed transitions, then drive the FSM with events.
Unlike `agent-conversation-state` which has a fixed Phase enum, this crate
lets you define your own states as strings and declare transitions.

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
*/

use std::collections::HashMap;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionError {
    pub from: String,
    pub event: String,
}

impl std::fmt::Display for TransitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no transition from '{}' on '{}'", self.from, self.event)
    }
}

/// A transition rule: from + event -> to.
#[derive(Debug, Clone)]
struct Rule {
    from: String,
    event: String,
    to: String,
}

/// Generic labeled state machine.
#[derive(Debug)]
pub struct StateMachine {
    current: String,
    rules: Vec<Rule>,
    history: Vec<(String, String)>, // (event, to_state)
    terminal_states: Vec<String>,
    context: HashMap<String, Value>,
}

impl StateMachine {
    pub fn new(initial: impl Into<String>) -> Self {
        Self {
            current: initial.into(),
            rules: Vec::new(),
            history: Vec::new(),
            terminal_states: Vec::new(),
            context: HashMap::new(),
        }
    }

    /// Register a transition: (from, event) -> to.
    pub fn add_transition(
        &mut self,
        from: impl Into<String>,
        event: impl Into<String>,
        to: impl Into<String>,
    ) {
        self.rules.push(Rule { from: from.into(), event: event.into(), to: to.into() });
    }

    /// Mark a state as terminal (no further transitions expected).
    pub fn mark_terminal(&mut self, state: impl Into<String>) {
        self.terminal_states.push(state.into());
    }

    /// Apply an event. Returns the new state or Err if no rule matches.
    pub fn transition(&mut self, event: impl Into<String>) -> Result<&str, TransitionError> {
        let event = event.into();
        let from = self.current.clone();
        if let Some(rule) = self.rules.iter().find(|r| r.from == from && r.event == event) {
            let to = rule.to.clone();
            self.history.push((event, to.clone()));
            self.current = to;
            Ok(&self.current)
        } else {
            Err(TransitionError { from, event })
        }
    }

    pub fn current(&self) -> &str { &self.current }

    pub fn is_terminal(&self) -> bool {
        self.terminal_states.contains(&self.current)
    }

    /// Events available from the current state.
    pub fn available_events(&self) -> Vec<&str> {
        self.rules.iter()
            .filter(|r| r.from == self.current)
            .map(|r| r.event.as_str())
            .collect()
    }

    /// States reachable from the current state.
    pub fn reachable_states(&self) -> Vec<&str> {
        self.rules.iter()
            .filter(|r| r.from == self.current)
            .map(|r| r.to.as_str())
            .collect()
    }

    pub fn history(&self) -> &[(String, String)] { &self.history }

    pub fn transition_count(&self) -> usize { self.history.len() }

    pub fn set_ctx(&mut self, key: impl Into<String>, value: Value) {
        self.context.insert(key.into(), value);
    }

    pub fn get_ctx(&self, key: &str) -> Option<&Value> {
        self.context.get(key)
    }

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
    fn history_tracked() {
        let mut sm = traffic_light();
        sm.transition("go").unwrap();
        assert_eq!(sm.transition_count(), 1);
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
    fn reset_to_clears_history() {
        let mut sm = traffic_light();
        sm.transition("go").unwrap();
        sm.reset_to("red");
        assert_eq!(sm.current(), "red");
        assert_eq!(sm.transition_count(), 0);
    }

    #[test]
    fn error_has_details() {
        let mut sm = traffic_light();
        let err = sm.transition("wrong").unwrap_err();
        assert_eq!(err.from, "red");
        assert_eq!(err.event, "wrong");
    }
}
