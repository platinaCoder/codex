use super::PreviousSectionState;
use super::SectionTransition;
use super::WorldStateHash;
use super::WorldStateSection;
use super::WorldStateUpdate;
use crate::context::DeveloperInstructions;

const NOTICE: &str = "Current SIDE role instructions follow. These replace previously provided SIDE role instructions, including older restrictions on typed ticket dispatch. Other developer instructions remain in effect.";

pub(crate) struct SideRoleInstructionsState {
    instructions: String,
}

impl SideRoleInstructionsState {
    pub(crate) fn new(instructions: &str) -> Self {
        Self {
            instructions: instructions.to_owned(),
        }
    }
}

impl WorldStateSection for SideRoleInstructionsState {
    const ID: &'static str = "side_role_instructions";
    type Snapshot = WorldStateHash;

    fn has_retained_fragment_matcher() -> bool {
        true
    }

    fn matches_retained_fragment(role: &str, text: &str) -> bool {
        role == "developer" && text.contains(NOTICE)
    }

    fn render_diff(
        &self,
        previous: PreviousSectionState<'_, Self::Snapshot>,
    ) -> SectionTransition<Self::Snapshot> {
        let fragment = DeveloperInstructions::new(format!("{NOTICE}\n\n{}", self.instructions));
        let current = WorldStateHash::from_fragment(&fragment);
        if matches!(previous, PreviousSectionState::Known(previous) if previous == &current) {
            return (None, Vec::new());
        }
        // Missing snapshots include pre-migration resumed histories. Always emit
        // current policy there; retained legacy prose is not proof of freshness.
        (
            Some(current),
            vec![WorldStateUpdate::fragment(fragment).standalone()],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::ContextualUserFragment;
    use crate::context::world_state::WorldState;
    use codex_protocol::models::ResponseItem;

    #[test]
    fn resumed_side_policy_refreshes_once_and_changes_refresh_again() {
        let mut history: Vec<ResponseItem> = vec![ContextualUserFragment::into(
            DeveloperInstructions::new("Legacy SIDE: only implement_ticket is allowed"),
        )];
        let mut previous = None;
        for instructions in ["SIDE may resume_ticket_review", "SIDE updated policy"] {
            let mut world = WorldState::default();
            world.add_section(SideRoleInstructionsState::new(instructions));
            let (snapshot, fragments) =
                world.render_history_fragment_diff(previous.as_ref(), &history);
            let updates = fragments
                .into_iter()
                .map(ContextualUserFragment::into_boxed_response_item)
                .collect::<Vec<_>>();
            assert_eq!(updates.len(), 1);
            assert_eq!(
                updates[0],
                ContextualUserFragment::into(DeveloperInstructions::new(format!(
                    "{NOTICE}\n\n{instructions}"
                )))
            );
            history.extend(updates);
            // Serialize/deserialize the baseline as cold resume does.
            let snapshot =
                serde_json::from_str(&serde_json::to_string(&snapshot).unwrap()).unwrap();
            assert!(
                world
                    .render_history_fragment_diff(Some(&snapshot), &history)
                    .1
                    .is_empty()
            );
            assert_eq!(
                world
                    .render_history_fragment_diff(Some(&snapshot), &[])
                    .1
                    .len(),
                1
            );
            previous = Some(snapshot);
        }
        // Compaction/new windows still receive a complete current policy.
        let state = SideRoleInstructionsState::new("current");
        assert_eq!(state.render_diff(PreviousSectionState::Absent).1.len(), 1);
        assert_eq!(state.render_diff(PreviousSectionState::Unknown).1.len(), 1);
    }
}
