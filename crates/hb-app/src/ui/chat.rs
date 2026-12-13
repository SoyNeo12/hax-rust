use super::*;
use crate::content::sfx::Sfx;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Normal,
    Controls,
    Mention,
    Announcement(u8),
}
impl Kind {
    pub(super) fn bold(self) -> bool {
        matches!(self, Self::Mention | Self::Announcement(1 | 4))
    }
    pub(super) fn italic(self) -> bool {
        matches!(self, Self::Announcement(2 | 5))
    }
}
fn player_style(
    local: Option<&str>,
    message: &str,
    chat: bool,
    highlight: bool,
) -> (Kind, Option<Sfx>) {
    let mention = local.is_some_and(|s| message.contains(&format!("@{}", s.replace(' ', "_"))));
    (
        if mention { Kind::Mention } else { Kind::Normal },
        if mention && highlight {
            Some(Sfx::Highlight)
        } else {
            chat.then_some(Sfx::Chat)
        },
    )
}
fn announcement_sound(ln: u8, chat: bool) -> Option<Sfx> {
    match (chat, ln) {
        (true, 1) => Some(Sfx::Chat),
        (true, 2) => Some(Sfx::Highlight),
        _ => None,
    }
}

pub(super) fn announcement_action(args: &[serde_json::Value]) -> LiveEvent {
    let message = js::string_or(args.first(), "");
    let color = args.get(2).filter(|v| !v.is_null()).map_or(-1, js::int32);
    let style = match js::string_or(args.get(3), "normal")
        .to_ascii_lowercase()
        .as_str()
    {
        "bold" => 1,
        "italic" => 2,
        "small" => 3,
        "small-bold" => 4,
        "small-italic" => 5,
        _ => 0,
    };
    LiveEvent::Chat {
        message,
        color,
        style,
        ln: args.get(4).map_or(0, js::int32) as u8,
    }
}
impl Shell {
    pub(super) fn player_chat(&mut self, name: &str, message: &str) {
        let local = self
            .local
            .and_then(|id| self.game.as_ref()?.player(id))
            .map(|p| p.name.as_str());
        let (kind, sound) = player_style(
            local,
            message,
            self.settings.sound_chat,
            self.settings.sound_highlight,
        );
        self.push_line(format!("{name}: {message}"), theme::get().TEXT, kind);
        if let Some(s) = sound {
            self.play_sfx(s);
        }
    }
    pub(super) fn announcement(&mut self, message: String, color: i32, style: u8, ln: u8) {
        let ink = if color < 0 {
            theme::get().TEXT
        } else {
            Color::from_rgba((color >> 16) as u8, (color >> 8) as u8, color as u8, 255)
        };
        self.push_line(message, ink, Kind::Announcement(style));
        if let Some(s) = announcement_sound(ln, self.settings.sound_chat) {
            self.play_sfx(s);
        }
    }
    pub(super) fn allow_chat(&mut self, actor: u32, message: &str) -> bool {

        if self.plugin_host_game().is_none() {
            return true;
        }
        let room = self.plugin_room_snapshot();
        let player = panda_player(&room, actor);
        let results = self.plugins.call_hook_result(
            "onPlayerChat",
            &[player, serde_json::json!(message)],
            &room,
        );
        self.apply_plugin_actions();
        !results.contains(&Some(serde_json::Value::Bool(false)))
    }
}

