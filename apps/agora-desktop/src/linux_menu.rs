//! The Linux desktop's global menu: Ágora's commands handed to the shared `nodalia-global-menu`
//! exporter, which puts them in the desktop's top bar (Nodalia's). The hamburger menu in the
//! window stays: it is where NDL keeps Preferences, Keyboard shortcuts and About on every desktop.
//!
//! The registration names this process rather than a window (a Wayland window has no global id),
//! so only a registrar that pairs a menu with its window by process can show it: Nodalix's. A
//! chosen item reaches the app as a command id, which [`crate::app::App`] turns into the same
//! action its button would send.

use nodalia_global_menu::{Action, Entry, Menu};

/// One command in the global menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// What the app runs when it is chosen (`app.preferences`).
    pub id: &'static str,
    /// The top-level menu it is in, already translated.
    pub menu: String,
    pub label: String,
    pub enabled: bool,
}

/// The items as the exporter's menus: each menu in the order it first appears, then its items.
/// An item whose id is empty is a separator.
fn menus(items: &[Item]) -> Vec<Menu> {
    let mut titles: Vec<&str> = Vec::new();
    for item in items {
        if !titles.contains(&item.menu.as_str()) {
            titles.push(&item.menu);
        }
    }
    titles
        .into_iter()
        .map(|title| {
            let entries = items
                .iter()
                .filter(|i| i.menu == title)
                .map(|i| {
                    if i.id.is_empty() {
                        Entry::Separator
                    } else {
                        Entry::Action(Action::new(i.id, i.label.clone()).enabled(i.enabled))
                    }
                })
                .collect();
            Menu::new(title, entries)
        })
        .collect()
}

/// The exported menu, kept alive with its connection.
pub struct GlobalMenu {
    exporter: nodalia_global_menu::GlobalMenu,
}

impl GlobalMenu {
    /// Take a changed menu to the desktop. Unchanged menus cost a comparison.
    pub fn update(&self, items: &[Item]) {
        self.exporter.update(&menus(items));
    }

    /// The command ids chosen in the desktop's top bar since the last call.
    pub fn commands(&self) -> Vec<String> {
        self.exporter.take()
    }
}

/// Export the menu and register it with the desktop's registrar, now and whenever a registrar
/// appears. `None` without a session bus.
pub fn install(ctx: &egui::Context, items: &[Item]) -> Option<GlobalMenu> {
    let wake = ctx.clone();
    let exporter =
        nodalia_global_menu::GlobalMenu::start(&menus(items), move || wake.request_repaint());
    if exporter.is_none() {
        tracing::info!("global menu: no session bus");
    }
    exporter.map(|exporter| GlobalMenu { exporter })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &'static str, menu: &str, label: &str, enabled: bool) -> Item {
        Item {
            id,
            menu: menu.into(),
            label: label.into(),
            enabled,
        }
    }

    fn items() -> Vec<Item> {
        vec![
            item("app.preferences", "Ágora", "Preferences", true),
            item("", "Ágora", "", true),
            item("app.logout", "Ágora", "Log_out", true),
            item("workspace.invite", "Workspace", "Invite people", false),
        ]
    }

    #[test]
    fn menus_keep_their_order_and_items() {
        let out = menus(&items());
        assert_eq!(
            out.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(),
            vec!["Ágora", "Workspace"]
        );
        let first = out
            .first()
            .map(|m| m.entries.as_slice())
            .unwrap_or_default();
        assert_eq!(first.len(), 3);
        assert!(
            matches!(first.first(), Some(Entry::Action(a)) if a.id == "app.preferences" && a.enabled)
        );
        assert!(matches!(first.get(1), Some(Entry::Separator)));
        assert!(matches!(first.get(2), Some(Entry::Action(a)) if a.label == "Log_out"));
    }

    #[test]
    fn a_disabled_item_stays_in_the_menu_but_disabled() {
        let out = menus(&items());
        let second = out.get(1).map(|m| m.entries.as_slice()).unwrap_or_default();
        assert!(matches!(second.first(), Some(Entry::Action(a)) if !a.enabled));
    }
}
