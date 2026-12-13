use super::types::{PandaPlugin, PandaRoomEvent, PluginValue, PluginVariable, SelectOption};

const TEXT_STYLE_OPTIONS: [(&str, &str); 6] = [
    ("Normal", "normal"),
    ("Negrita", "bold"),
    ("Cursiva", "italic"),
    ("Pequeño", "small"),
    ("Pequeño + Negrita", "small-bold"),
    ("Pequeño + Cursiva", "small-italic"),
];

const SOUND_OPTIONS: [(&str, f64); 3] = [("Silencioso", 0.0), ("Normal", 1.0), ("Mención", 2.0)];

fn text(key: &str, label: &str, default: &str) -> PluginVariable {
    PluginVariable::Text {
        key: key.into(),
        label: label.into(),
        default: default.into(),
        placeholder: None,
    }
}

fn boolean(key: &str, label: &str, default: bool) -> PluginVariable {
    PluginVariable::Boolean {
        key: key.into(),
        label: label.into(),
        default,
    }
}

fn number(key: &str, label: &str, default: f64) -> PluginVariable {
    PluginVariable::Number {
        key: key.into(),
        label: label.into(),
        default: Some(default),
        min: None,
        max: None,
        step: None,
        placeholder: None,
    }
}

fn color(key: &str, label: &str, default: &str) -> PluginVariable {
    PluginVariable::Color {
        key: key.into(),
        label: label.into(),
        default: default.into(),
    }
}

fn style_select(key: &str, label: &str, default: &str) -> PluginVariable {
    PluginVariable::Select {
        key: key.into(),
        label: label.into(),
        default: PluginValue::String(default.into()),
        options: TEXT_STYLE_OPTIONS
            .iter()
            .map(|(option_label, value)| SelectOption {
                label: (*option_label).into(),
                value: PluginValue::String((*value).into()),
            })
            .collect(),
    }
}

pub fn join_message() -> PandaPlugin {
    PandaPlugin {
        id: "join-message".into(),
        name: "Mensaje de Bienvenida".into(),
        enabled: false,
        variables: vec![
            text("message", "Mensaje", "¡Bienvenido a la sala {n}!"),
            PluginVariable::Number {
                key: "playerId".into(),
                label: "Id del jugador (o nada si quieres que se mande a todos)".into(),

                default: None,
                min: Some(0.0),
                max: None,
                step: None,
                placeholder: None,
            },
            color("color", "Color del mensaje", "#ffd54f"),
            style_select("style", "Estilo del texto", "normal"),
            PluginVariable::Select {
                key: "sound".into(),
                label: "Sonido del anuncio".into(),
                default: PluginValue::Number(0.0),
                options: SOUND_OPTIONS
                    .iter()
                    .map(|(label, value)| SelectOption {
                        label: (*label).into(),
                        value: PluginValue::Number(*value),
                    })
                    .collect(),
            },
        ],
        events: vec![PandaRoomEvent::OnPlayerJoin],
    }
}

pub fn goal_announcer() -> PandaPlugin {
    PandaPlugin {
        id: "goal-announcer".into(),
        name: "Goleadores y asistencias".into(),
        enabled: false,
        variables: vec![
            text("goal-message", "Mensaje de gol", "¡GOOOOL de {n}!"),
            boolean("showAssist", "Anunciar asistencia", false),
            boolean("showOwnGoals", "Anunciar autogoles", false),
            boolean("showScore", "Anunciar marcador", false),
            text(
                "assist-message",
                "Mensaje de asistencia",
                "¡Asistencia de {n}!",
            ),
            text("owngoal-message", "Mensaje de autogol", "¡Autogol de {n}!"),
            text("score-message", "Mensaje de marcador", "Rojo {r}-{b} Azul"),
            color("color", "Color del anuncio", "#ffd54f"),
            style_select("style", "Estilo del texto", "normal"),
        ],
        events: vec![
            PandaRoomEvent::OnGameStart,
            PandaRoomEvent::OnPlayerBallKick,
            PandaRoomEvent::OnTeamGoal,
        ],
    }
}

pub fn powershot() -> PandaPlugin {
    PandaPlugin {
        id: "powershot".into(),
        name: "Powershot".into(),
        enabled: false,
        variables: vec![
            boolean("comba-active", "Activar Comba", false),
            number("comba-gravity", "Gravedad de la comba", 0.05),
            number("power-speed", "Potencia del power", 1.8),
            number("active-time", "Tiempo de activación (milisegundos)", 1400.0),
            color("power-color", "Color del power", "#FF0000"),
            number("reset-time", "Tiempo de reinicio (milisegundos)", 1200.0),
        ],
        events: vec![
            PandaRoomEvent::OnGameStart,
            PandaRoomEvent::OnGameStop,
            PandaRoomEvent::OnPlayerBallControlStart,
            PandaRoomEvent::OnPlayerBallControlEnd,
            PandaRoomEvent::OnPlayerBallKick,
        ],
    }
}

pub fn builtin_plugins() -> Vec<PandaPlugin> {
    let event_plugin = |id: &str, name: &str, event| PandaPlugin {
        id: id.into(),
        name: name.into(),
        enabled: false,
        variables: Vec::new(),
        events: vec![event],
    };
    vec![
        join_message(),
        goal_announcer(),
        powershot(),
        event_plugin(
            "score-command",
            "Marcador (!score)",
            PandaRoomEvent::OnPlayerChat,
        ),
        event_plugin(
            "victory-notice",
            "Resultado final",
            PandaRoomEvent::OnTeamVictory,
        ),
    ]
}

pub fn find_builtin(id: &str) -> Option<PandaPlugin> {
    builtin_plugins().into_iter().find(|plugin| plugin.id == id)
}

