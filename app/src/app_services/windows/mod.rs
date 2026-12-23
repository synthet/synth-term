#[cfg(any(test, feature = "release_bundle"))]
use std::time::Duration;

#[cfg(any(test, feature = "release_bundle"))]
use instant::Instant;
use registry::register_uri_handler;
#[cfg(feature = "release_bundle")]
use warp_errors::report_error;
use warpui::AppContext;
#[cfg(feature = "release_bundle")]
use {
    service_impl::forward_uri_to_sole_running_instance,
    single_instance_manager::SingleInstanceManager, thiserror::Error, url::Url,
    warp_core::channel::ChannelState,
};

mod registry;
#[cfg(feature = "release_bundle")]
mod service_impl;
#[cfg(feature = "release_bundle")]
mod single_instance_manager;

#[derive(Error, Debug)]
#[cfg(feature = "release_bundle")]
pub enum StartupArgsForwardingError {
    #[error("should not forward arguments after an auto-update")]
    IgnoredAfterAutoUpdate,
    /// The crash recovery watcher process, spawned by the main instance on
    /// every launch, must not forward a new-window URL back to its parent,
    /// which would open a duplicate window.
    #[error("should not forward arguments from the crash recovery process")]
    IgnoredForCrashRecoveryProcess,
    #[error("there is no other instance of Warp")]
    NoExistingInstance,
    #[error("failed to construct url")]
    CouldNotCreateUrl(#[from] url::ParseError),
    #[error("IPC Client failed to send message")]
    IpcError(#[from] ipc::ClientError),
    #[error("Win32 error")]
    WindowsError(#[from] windows::core::Error),
}

#[cfg(feature = "release_bundle")]
pub fn pass_startup_args_to_existing_instance(
    args: &warp_cli::AppArgs,
) -> Result<(), StartupArgsForwardingError> {
    if args.finish_update {
        return Err(StartupArgsForwardingError::IgnoredAfterAutoUpdate);
    }
    if crate::crash_recovery::is_crash_recovery_process(args) {
        return Err(StartupArgsForwardingError::IgnoredForCrashRecoveryProcess);
    }
    if SingleInstanceManager::is_sole_running_instance()? {
        return Err(StartupArgsForwardingError::NoExistingInstance);
    }

    let urls = if args.urls.is_empty() {
        // If there are no URLs on the command line, send one to open a new
        // window using the same current working directory as this process.
        let mut open_new_url = format!("{}://action/new_window", ChannelState::url_scheme());
        if let Ok(current_dir) = std::env::current_dir() {
            match current_dir.into_os_string().into_string() {
                Ok(current_dir) => open_new_url.push_str(&format!("?path={}", current_dir)),
                Err(os_string) => {
                    report_error!(
                        "Failed to convert OsString to String",
                        extra: { "os_string" => ?os_string }
                    );
                }
            }
        }
        vec![Url::parse(&open_new_url)?]
    } else {
        args.urls.clone()
    };

    // SYNTH-FORK(windows-instance-handoff)
    // The main instance takes the mutex early in startup but only opens its URI pipe once app
    // services initialize, and keeps the mutex while it shuts down. A launch that lands in either
    // window (sign-in autostart racing a session restore, a restart, a crash-recovery takeover)
    // finds the mutex held but no pipe. Retry for a while instead of immediately starting a
    // second instance, and take over if the previous holder has exited.
    const RETRY_WINDOW: Duration = Duration::from_secs(10);
    const RETRY_INTERVAL: Duration = Duration::from_millis(250);
    let outcome = hand_off_with_retry(
        RETRY_WINDOW,
        RETRY_INTERVAL,
        || {
            warpui::r#async::block_on(forward_uri_to_sole_running_instance(urls.clone()))
                .map_err(StartupArgsForwardingError::from)
        },
        |err| matches!(err, StartupArgsForwardingError::IpcError(err) if err.is_server_not_found()),
        || Ok(SingleInstanceManager::retry_become_sole_running_instance()?),
    )?;
    match outcome {
        HandOffOutcome::Forwarded => Ok(()),
        HandOffOutcome::BecameSoleInstance => Err(StartupArgsForwardingError::NoExistingInstance),
    }
}

#[cfg(any(test, feature = "release_bundle"))]
#[derive(Debug, PartialEq, Eq)]
enum HandOffOutcome {
    /// The main instance received the URLs.
    Forwarded,
    /// The main instance exited, and this process took its place.
    BecameSoleInstance,
}

/// Calls `forward` until it succeeds, fails with an error that `is_not_ready` rejects, or
/// `retry_window` has passed. Between attempts, `try_become_sole` checks whether the main
/// instance has exited.
#[cfg(any(test, feature = "release_bundle"))]
fn hand_off_with_retry<E>(
    retry_window: Duration,
    retry_interval: Duration,
    mut forward: impl FnMut() -> Result<(), E>,
    is_not_ready: impl Fn(&E) -> bool,
    mut try_become_sole: impl FnMut() -> Result<bool, E>,
) -> Result<HandOffOutcome, E> {
    let deadline = Instant::now() + retry_window;
    loop {
        match forward() {
            Ok(()) => return Ok(HandOffOutcome::Forwarded),
            Err(err) if is_not_ready(&err) && Instant::now() < deadline => {
                std::thread::sleep(retry_interval);
                if try_become_sole()? {
                    return Ok(HandOffOutcome::BecameSoleInstance);
                }
            }
            Err(err) => return Err(err),
        }
    }
}

pub(super) fn init(_ctx: &mut AppContext) {
    #[cfg(feature = "release_bundle")]
    _ctx.add_singleton_model(SingleInstanceManager::new);
    register_uri_handler();
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
