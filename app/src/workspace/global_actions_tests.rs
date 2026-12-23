use std::sync::mpsc::sync_channel;

use warpui::App;

use super::*;
use crate::GlobalResourceHandles;
use crate::system::shutdown::note_session_ending;
use crate::test_util::settings::initialize_settings_for_tests;
use crate::workspace::WorkspaceRegistry;

// Latches a process-global flag; nextest runs every test in its own process.
#[test]
fn session_is_not_saved_while_the_os_session_is_ending() {
    App::test((), |mut app| async move {
        initialize_settings_for_tests(&mut app);
        let (sender, receiver) = sync_channel(2);
        let mut handles = GlobalResourceHandles::mock(&mut app);
        handles.model_event_sender = Some(sender);
        app.add_singleton_model(|_| GlobalResourceHandlesProvider::new(handles));
        app.add_singleton_model(|_| CrossWindowTabDrag::new());
        app.add_singleton_model(|_| WorkspaceRegistry::new());

        app.update(|ctx| save_app(&(), ctx));
        assert!(matches!(receiver.try_recv(), Ok(ModelEvent::Snapshot(_))));

        note_session_ending();
        app.update(|ctx| save_app(&(), ctx));
        assert!(receiver.try_recv().is_err());
    });
}
