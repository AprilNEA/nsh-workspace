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
    let layout = computed(move || {
        workspace.with(|w| {
            if w.layout().maximized().is_some() {
                dock::dock_area_layout(&crate::Layout::new())
            } else {
                dock::dock_area_layout(w.layout())
            }
        })
    });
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
                if w.layout().maximized().is_some() {
                    return Vec::new();
                }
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

/// Displays the active maximized panel in a single, full-surface host. Mount
/// after [`floating_panels`] in the same positioned parent when supporting zoom.
/// Both other hosts suspend rendering until zoom ends or focus switches away.
pub fn maximized_panel<T: 'static, E: IntoElement + 'static>(
    workspace: ReadSignal<Workspace<T>>,
    render: impl Fn(&PanelId) -> E + 'static,
) -> AnyElement {
    each(
        move || {
            workspace.with(|w| {
                w.layout()
                    .maximized()
                    .cloned()
                    .into_iter()
                    .collect::<Vec<_>>()
            })
        },
        PanelId::clone,
        move |entry, _| {
            let id = entry.get_untracked();
            view().absolute().inset_0().child(render(&id))
        },
    )
}

impl<T> Workspace<T> {
    /// Accepts a controlled DockArea edit, including nested splits and region sizes.
    /// The application can call this inside `on_layout_change`.
    ///
    /// # Errors
    /// Rejects malformed trees, stale IDs and policy violations atomically.
    pub fn apply_dock_area_layout(
        &mut self,
        next: &nsh_base::dock::DockAreaLayout,
    ) -> Result<(), dock::DockAreaChangeError> {
        self.edit(|layout| dock::apply_dock_area_layout(layout, next))
    }
}
