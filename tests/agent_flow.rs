//! Integration tests that drive `StateMachine` through the public API only,
//! modeling a small agent control flow (the kind of use case this crate targets).

use agent_state_machine::{StateMachine, TransitionError};
use serde_json::json;

/// Build a small agent loop:
///
/// idle --start--> planning --plan--> acting --observe--> acting (loop)
/// acting --done--> finished (terminal)
/// acting --fail--> failed   (terminal)
fn agent_loop() -> StateMachine {
    let mut sm = StateMachine::new("idle");
    sm.add_transition("idle", "start", "planning");
    sm.add_transition("planning", "plan", "acting");
    sm.add_transition("acting", "observe", "acting");
    sm.add_transition("acting", "done", "finished");
    sm.add_transition("acting", "fail", "failed");
    sm.mark_terminal("finished");
    sm.mark_terminal("failed");
    sm
}

#[test]
fn happy_path_reaches_terminal() {
    let mut sm = agent_loop();

    sm.transition("start").unwrap();
    sm.transition("plan").unwrap();
    // A couple of observe loops in the acting state.
    sm.transition("observe").unwrap();
    sm.transition("observe").unwrap();
    assert_eq!(sm.current(), "acting");
    assert!(!sm.is_terminal());

    sm.transition("done").unwrap();
    assert_eq!(sm.current(), "finished");
    assert!(sm.is_terminal());
    assert_eq!(sm.transition_count(), 5);
}

#[test]
fn failure_path_reaches_terminal() {
    let mut sm = agent_loop();
    sm.transition("start").unwrap();
    sm.transition("plan").unwrap();
    sm.transition("fail").unwrap();
    assert_eq!(sm.current(), "failed");
    assert!(sm.is_terminal());
}

#[test]
fn rejected_event_is_a_no_op() {
    let mut sm = agent_loop();
    // "plan" is not valid from "idle".
    let err: TransitionError = sm.transition("plan").unwrap_err();
    assert_eq!(err.from, "idle");
    assert_eq!(err.event, "plan");
    // State and history are unchanged after a rejected event.
    assert_eq!(sm.current(), "idle");
    assert_eq!(sm.transition_count(), 0);
}

#[test]
fn introspection_reflects_current_state() {
    let mut sm = agent_loop();
    sm.transition("start").unwrap();
    sm.transition("plan").unwrap();

    // From "acting" three events are available.
    let mut events = sm.available_events_unique();
    events.sort_unstable();
    assert_eq!(events, vec!["done", "fail", "observe"]);

    assert!(sm.can("done"));
    assert!(!sm.can("start"));
    assert_eq!(sm.peek("done"), Some("finished"));
}

#[test]
fn states_enumerates_the_whole_graph() {
    let sm = agent_loop();
    assert_eq!(
        sm.states(),
        vec!["acting", "failed", "finished", "idle", "planning"]
    );
}

#[test]
fn context_persists_across_transitions_and_resets_with_reset_to() {
    let mut sm = agent_loop();
    sm.set_ctx("attempts", json!(0));
    sm.transition("start").unwrap();
    sm.transition("plan").unwrap();
    sm.set_ctx("attempts", json!(1));
    assert_eq!(sm.get_ctx("attempts"), Some(&json!(1)));

    sm.reset_to("idle");
    // reset_to clears context and history but preserves the rule graph.
    assert_eq!(sm.get_ctx("attempts"), None);
    assert_eq!(sm.transition_count(), 0);
    sm.transition("start").unwrap();
    assert_eq!(sm.current(), "planning");
}

#[test]
fn agent_loop_is_deterministic() {
    assert!(agent_loop().is_deterministic());
}

#[test]
fn try_add_transition_guards_against_conflicting_wiring() {
    let mut sm = StateMachine::new("idle");
    sm.try_add_transition("idle", "start", "planning").unwrap();
    // Wiring the same trigger to a different state is rejected.
    let err = sm
        .try_add_transition("idle", "start", "acting")
        .unwrap_err();
    assert_eq!(err.existing_to, "planning");
    assert_eq!(err.attempted_to, "acting");
    // The original rule is still intact.
    sm.transition("start").unwrap();
    assert_eq!(sm.current(), "planning");
}
