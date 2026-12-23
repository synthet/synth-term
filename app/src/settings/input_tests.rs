use warp_core::channel::{Channel, ChannelState};

use super::*;

#[test]
fn ai_command_search_hash_trigger_is_not_offered_in_oss() {
    assert_eq!(
        ChannelState::channel(),
        Channel::Oss,
        "unit tests run as Channel::Oss"
    );
    // `#` would open AI Command Search, which needs Warp-hosted inference.
    assert!(!ai_command_search_hash_trigger_offered());
}
