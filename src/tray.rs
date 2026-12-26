use crate::{labels::Lang, osc::Action, platform};
use eframe::egui::{Context, IconData};
use std::sync::mpsc::Sender;
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuId, MenuItem},
};

const OPEN: &str = "open";
const QUIT: &str = "quit";

pub struct Tray {
    _icon: TrayIcon,
    open: MenuItem,
    quit: MenuItem,
}
impl Tray {
    pub fn new(icon: IconData, lang: Lang, tx: Sender<Action>, ctx: &Context) -> Option<Self> {
        let [open, quit] = labels(lang);
        let open = MenuItem::with_id(OPEN, open, true, None);
        let quit = MenuItem::with_id(QUIT, quit, true, None);
        let menu = Menu::with_items(&[&open, &quit]).ok()?;
        let icon = Icon::from_rgba(icon.rgba, icon.width, icon.height).ok()?;
        // Both handlers run while the console may be hidden, where a plain repaint
        // request is never answered, so the queued action has to wake it.
        let (send, wake) = (tx.clone(), ctx.clone());
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let Some(action) = clicked(&event) {
                let _ = send.send(action);
                platform::wake_console(&wake);
            }
        }));
        let wake = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if let Some(action) = chosen(&event.id) {
                let _ = tx.send(action);
                platform::wake_console(&wake);
            }
        }));
        let icon = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("VRCLT")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        Some(Self {
            _icon: icon,
            open,
            quit,
        })
    }
    pub fn set_language(&self, lang: Lang) {
        let [open, quit] = labels(lang);
        self.open.set_text(open);
        self.quit.set_text(quit);
    }
}
fn labels(l: Lang) -> [&'static str; 2] {
    [
        l.t("열기", "Open", "開く", "打开"),
        l.t("종료", "Quit", "終了", "退出"),
    ]
}
/// A left click opens the console. The right button belongs to the menu.
fn clicked(event: &TrayIconEvent) -> Option<Action> {
    matches!(
        event,
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
    )
    .then_some(Action::Show)
}
fn chosen(id: &MenuId) -> Option<Action> {
    match id.as_ref() {
        OPEN => Some(Action::Show),
        QUIT => Some(Action::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tray_icon::{Rect, TrayIconId, dpi::PhysicalPosition};

    fn click(button: MouseButton, button_state: MouseButtonState) -> Option<Action> {
        clicked(&TrayIconEvent::Click {
            id: TrayIconId::new("test"),
            position: PhysicalPosition::new(0., 0.),
            rect: Rect::default(),
            button,
            button_state,
        })
    }

    #[test]
    fn a_left_click_opens_the_console_and_a_right_click_leaves_it_to_the_menu() {
        use MouseButton::*;
        use MouseButtonState::*;
        assert!(matches!(click(Left, Up), Some(Action::Show)));
        assert!(click(Left, Down).is_none());
        assert!(click(Right, Down).is_none());
        assert!(click(Right, Up).is_none());
    }

    #[test]
    fn menu_items_open_and_quit_in_every_language() {
        assert!(matches!(chosen(&MenuId::new(OPEN)), Some(Action::Show)));
        assert!(matches!(chosen(&MenuId::new(QUIT)), Some(Action::Quit)));
        assert!(chosen(&MenuId::new("other")).is_none());
        for code in Lang::CODES {
            let [open, quit] = labels(Lang::new(code));
            assert!(!open.is_empty() && !quit.is_empty() && open != quit);
        }
    }
}
