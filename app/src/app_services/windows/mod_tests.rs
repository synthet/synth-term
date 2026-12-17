use std::cell::Cell;
use std::time::Duration;

use super::*;

#[derive(Debug, PartialEq, Eq)]
enum TestError {
    NotReady,
    Fatal,
}

fn is_not_ready(err: &TestError) -> bool {
    *err == TestError::NotReady
}

#[test]
fn hand_off_retries_until_the_main_instance_is_ready() {
    let attempts = Cell::new(0);
    let outcome = hand_off_with_retry(
        Duration::from_secs(60),
        Duration::ZERO,
        || {
            attempts.set(attempts.get() + 1);
            if attempts.get() < 3 {
                Err(TestError::NotReady)
            } else {
                Ok(())
            }
        },
        is_not_ready,
        || Ok(false),
    );
    assert_eq!(outcome, Ok(HandOffOutcome::Forwarded));
    assert_eq!(attempts.get(), 3);
}

#[test]
fn hand_off_takes_over_when_the_main_instance_exits() {
    let attempts = Cell::new(0);
    let checks = Cell::new(0);
    let outcome = hand_off_with_retry(
        Duration::from_secs(60),
        Duration::ZERO,
        || {
            attempts.set(attempts.get() + 1);
            Err(TestError::NotReady)
        },
        is_not_ready,
        || {
            checks.set(checks.get() + 1);
            Ok(checks.get() == 2)
        },
    );
    assert_eq!(outcome, Ok(HandOffOutcome::BecameSoleInstance));
    assert_eq!(attempts.get(), 2);
}

#[test]
fn hand_off_gives_up_after_the_retry_window() {
    let outcome = hand_off_with_retry(
        Duration::ZERO,
        Duration::ZERO,
        || Err(TestError::NotReady),
        is_not_ready,
        || panic!("must not retry after the window has passed"),
    );
    assert_eq!(outcome, Err(TestError::NotReady));
}

#[test]
fn hand_off_does_not_retry_other_errors() {
    let outcome = hand_off_with_retry(
        Duration::from_secs(60),
        Duration::ZERO,
        || Err(TestError::Fatal),
        is_not_ready,
        || panic!("must not retry after a fatal error"),
    );
    assert_eq!(outcome, Err(TestError::Fatal));
}
