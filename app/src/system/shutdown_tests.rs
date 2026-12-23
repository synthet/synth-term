use super::*;

// Latches a process-global flag; nextest runs every test in its own process.
#[test]
fn note_session_ending_latches() {
    assert!(!is_session_ending());

    note_session_ending();
    assert!(is_session_ending());

    note_session_ending();
    assert!(is_session_ending());
}
