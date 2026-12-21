use super::{format_request_usage, restored_filters};
use crate::ai::agent_conversations_model::{AgentManagementFilters, SourceFilter};
use crate::ai::ambient_agents::AgentSource;
use crate::app_state::PersistedAgentManagementFilters;
use crate::settings::UsageDisplayUnit;

/// The unit is resolved by the caller (see `effective_usage_unit`), so the formatter renders
/// whichever unit it is handed.
#[test]
fn request_usage_uses_selected_display_unit() {
    assert_eq!(
        format_request_usage(20.0, Some(36.0), UsageDisplayUnit::Dollars),
        "Usage: $0.36"
    );
    assert_eq!(
        format_request_usage(20.0, Some(36.0), UsageDisplayUnit::Credits),
        "Credits used: 20 credits"
    );
}

#[test]
fn request_usage_falls_back_to_credits_without_dollar_data() {
    assert_eq!(
        format_request_usage(20.0, None, UsageDisplayUnit::Dollars),
        "Credits used: 20 credits"
    );
}

fn persisted_with_source(source: SourceFilter) -> Option<PersistedAgentManagementFilters> {
    Some(PersistedAgentManagementFilters {
        filters: AgentManagementFilters {
            source,
            ..Default::default()
        },
    })
}

/// Without cloud agents the Source dropdown is hidden, so a saved cloud source must not
/// keep filtering out every local run.
#[test]
fn restored_filters_drop_saved_source_without_cloud_agents() {
    let filters = restored_filters(
        persisted_with_source(SourceFilter::Specific(AgentSource::Slack)),
        false,
    );
    assert_eq!(filters.source, SourceFilter::All);
}

#[test]
fn restored_filters_keep_saved_source_with_cloud_agents() {
    let filters = restored_filters(
        persisted_with_source(SourceFilter::Specific(AgentSource::Slack)),
        true,
    );
    assert_eq!(filters.source, SourceFilter::Specific(AgentSource::Slack));
}
