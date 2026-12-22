//! Capabilities are session-local and orthogonal.
use nsh_panel::{ClosePolicy, PanelAction, PanelPolicy};

#[test]
fn restrictions_are_independent() {
    use PanelAction::*;
    let default = PanelPolicy::default();
    assert_eq!(default.close(), ClosePolicy::Allow);
    let actions = [Move, Dock, Float, Resize, Minimize, Maximize, Pin];
    for action in actions {
        let restricted = default.deny(action).with_close(ClosePolicy::Confirm);
        for other in actions {
            assert_eq!(restricted.allows(other), action != other);
            assert!(!other.to_string().is_empty());
        }
        assert_eq!(
            restricted.allow(action),
            default.with_close(ClosePolicy::Confirm)
        );
    }
}
