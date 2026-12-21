//! Unstyled NSH hosts for one application surface.
use crate::{PanelId, Workspace, dock, float};
use nsh_base::dock::DockAreaElement;
use nsh_core::prelude::*;

/// Binds a controlled NSH dock area to the workspace's docked panels.
///
/// Supply `render_panel`, tab styling and `on_layout_change` on the returned
/// builder. The app decides which native edits to accept. Never interpret
/// `on_panel_remove` as a command to close a session: floating also unmounts it.
pub fn dock_area<T: 'static>(workspace: ReadSignal<Workspace<T>>) -> DockAreaElement {
    let layout = computed(move || workspace.with(|w| dock::dock_area_layout(w.layout())));
    nsh_base::dock_area().layout(move || layout.get())
}

/// Renders keyed floating frames in back-to-front order as siblings of a dock area.
///
/// Put this after [`dock_area`] in the same positioned parent. There is no
/// fullscreen overlay to intercept input over empty space. A frame keeps its
/// children during movement and stacking changes. A change of host remounts
/// the view, so resolve drafts or tasks from the long-lived session, not the view.
/// The caller supplies frame chrome, input handlers and accessibility labels.
pub fn floating_panels<T: 'static, E: IntoElement + 'static>(
    workspace: ReadSignal<Workspace<T>>,
    render: impl Fn(&PanelId) -> E + 'static,
) -> AnyElement {
    each(
        move || {
            workspace.with(|w| {
                w.windows()
                    .map(|(key, rect)| (key.clone(), rect))
                    .collect::<Vec<_>>()
            })
        },
        |(id, _)| id.clone(),
        move |entry, _| {
            let id = entry.with_untracked(|(key, _)| key.clone());
            float::floating_frame(move || entry.with(|(_, rect)| *rect)).child(render(&id))
        },
    )
}

impl<T> Workspace<T> {
    /// Accepts a controlled DockArea selection, tab reorder or move between regions.
    /// The application can call this inside `on_layout_change`.
    ///
    /// # Errors
    /// Rejects changes outside the portable layout model, such as a nested split
    /// or an edit with stale panel IDs. Leaves live sessions and layout untouched.
    pub fn apply_dock_area_layout(
        &mut self,
        next: &nsh_base::dock::DockAreaLayout,
    ) -> Result<(), dock::DockAreaChangeError> {
        dock::apply_dock_area_layout(&mut self.layout, next)
    }
}
