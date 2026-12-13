use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::quickjs::SandboxMeta;
use super::types::{PandaCustomScript, PandaPlugin, PandaRoomEvent, PluginVariable};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptDocEntry {
    pub signature: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptDoc {
    pub lifecycle: Vec<ScriptDocEntry>,
    pub events: Vec<ScriptDocEntry>,
    pub context: Vec<ScriptDocEntry>,
    pub room_api: Vec<ScriptDocEntry>,
}

impl Default for ScriptDoc {
    fn default() -> Self {
        Self::new()
    }
}

pub const GOAL_EXAMPLE: &str = include_str!("../../../../../docs/examples/contador-de-goles.js");

impl ScriptDoc {

    pub fn new() -> Self {
        Self {
            lifecycle: vec![
                entry(
                    "onLoad(ctx)",
                    "Se ejecuta una vez al cargar el script, antes de activarse.",
                ),
                entry("onEnable(ctx)", "Se ejecuta cuando el script se activa."),
                entry("onDisable(ctx)", "Se ejecuta cuando el script se desactiva."),
                entry(
                    "onVariableChange(key, value, ctx)",
                    "Se ejecuta al cambiar una variable desde el diálogo.",
                ),
            ],
            events: vec![
                entry(
                    "onGameStart(byPlayer, ctx)",
                    "Empieza el partido. byPlayer puede ser null.",
                ),
                entry(
                    "onGameStop(byPlayer, ctx)",
                    "Termina el partido. byPlayer puede ser null.",
                ),
                entry(
                    "onPlayerJoin(player, ctx)",
                    "Un jugador entra a la sala.",
                ),
                entry(
                    "onPlayerLeave(player, ctx)",
                    "Un jugador sale de la sala.",
                ),
                entry(
                    "onPlayerChat(player, message, ctx)",
                    "Mensaje de chat. Devuelve false para ocultarlo.",
                ),
                entry(
                    "onPlayerBallKick(player, ctx)",
                    "Un jugador golpea la pelota. player.kickVelocity trae la velocidad si está disponible.",
                ),
                entry(
                    "onTeamGoal(team, ctx)",
                    "Gol. team es 1 (rojo) o 2 (azul).",
                ),
                entry(
                    "onTeamVictory(team, ctx)",
                    "Fin del partido. team es el ganador: 1 (rojo) o 2 (azul).",
                ),
                entry(
                    "onPlayerAdminChange(changedPlayer, byPlayer, ctx)",
                    "Cambia el admin de un jugador. byPlayer puede ser null.",
                ),
                entry(
                    "onPlayerTeamChange(changedPlayer, byPlayer, ctx)",
                    "Cambia un jugador de equipo. byPlayer puede ser null.",
                ),
                entry(
                    "onPlayerKicked(kickedPlayer, reason, ban, byPlayer, ctx)",
                    "Expulsan a un jugador. ban indica si fue baneado.",
                ),
                entry("onPositionsReset(ctx)", "Se reinician las posiciones."),
                entry(
                    "onStadiumChange(newStadiumName, byPlayer, ctx)",
                    "Cambia el estadio. byPlayer puede ser null.",
                ),
                entry(
                    "onGamePause(byPlayer, ctx)",
                    "Se pausa el partido. byPlayer puede ser null.",
                ),
                entry(
                    "onGameUnpause(byPlayer, ctx)",
                    "Se reanuda el partido. byPlayer puede ser null.",
                ),
                entry(
                    "onPlayerBallControlStart(player, ctx)",
                    "Un jugador empieza a controlar la pelota.",
                ),
                entry(
                    "onPlayerBallControlEnd(player, ctx)",
                    "Un jugador deja de controlar la pelota.",
                ),
                entry("onTeamChange(player, team, previous, ctx)", "Equipo nuevo y anterior: 0 espectadores, 1 rojo, 2 azul."),
                entry("onKickRateLimitSet(min, rate, burst, byPlayer, ctx)", "El hoster ha cambiado el límite de patadas."),
            ],
            context: vec![
                entry(
                    "ctx.get(clave) / ctx.set(clave, valor)",
                    "Lee o cambia una variable del script.",
                ),
                entry(
                    "ctx.room",
                    "API de sala: anuncios, jugadores, puntuación, discos, partido y estadio.",
                ),
                entry(
                    "player",
                    "id, name, team (0 sin equipo, 1 rojo, 2 azul), admin, position, input, avatar y country.",
                ),
                entry("window.setTimeout(fn, ms) / window.clearTimeout(id)", "Programa o cancela una llamada. Al desactivar el plugin o salir de la sala se descartan sus temporizadores. No hay document, fetch ni setInterval."),
                entry("PandaPlugins.list() / PandaPlugins.scripts.list()", "Consulta el catálogo o los scripts guardados de este cliente, no los del rival. PandaPlugins.isEnabled(id) y PandaPlugins.getValues(id) consultan su estado y sus variables."),
                entry("scores", "red, blue, time, scoreLimit y timeLimit."),
                entry("variables: [{type: 'text', key: 'saludo', label: 'Saludo', default: 'Hola'}]", "Declara variables en el objeto que devuelves. Se editan en el catálogo; cada key debe ser única. Tipos: text, textarea, boolean, number, range, select y color."),
                entry("ctx.values / ctx.pluginId / ctx.log(mensaje)", "Valores actuales de tu script, su identificador y registro de diagnóstico."),
                entry("ctx.storage.getItem(key) / ctx.storage.setItem(key, texto)", "Almacenamiento local del cliente, compartido entre scripts. Usa un prefijo propio."),
                entry("ctx.room.available / InputFlags / CollisionFlags", "Propiedades de room: disponibilidad del hoster y máscaras numéricas de teclas y colisiones."),
            ],
            room_api: vec![
                entry("sendChat(message)", "Envía un mensaje como hoster."),
                entry(
                    "sendAnnouncement(message, targetId, color, style, sound)",
                    "Anuncio público: en el cliente nativo targetId se ignora; no envíes información privada. Color numérico o null; style normal, bold, italic, small, small-bold o small-italic; sound 0, 1 o 2.",
                ),
                entry(
                    "getPlayer(id) / getPlayerList() / getScores() / getBallPosition()",
                    "Consulta jugadores, marcador y posición de la pelota.",
                ),
                entry(
                    "setPlayerTeam(id, team) / setPlayerAdmin(id, admin)",
                    "Cambia el equipo o el admin de un jugador.",
                ),
                entry(
                    "kickPlayer(id, reason?, ban?) / clearBans()",
                    "Expulsa o banea jugadores y limpia los baneos.",
                ),
                entry(
                    "getDiscProperties(index) / setDiscProperties(index, props)",
                    "Lee o modifica un disco por índice.",
                ),
                entry(
                    "getPlayerDiscProperties(id) / setPlayerDiscProperties(id, props)",
                    "Lee o modifica el disco de un jugador.",
                ),
                entry(
                    "startGame() / stopGame() / pauseGame(pause)",
                    "Controla el estado del partido.",
                ),
                entry(
                    "setCustomStadium(contents) / setDefaultStadium(name)",
                    "Cambia el estadio.",
                ),
                entry(
                    "setTeamsLock(locked) / setTeamColors(team, angle, textColor, colors)",
                    "Bloquea equipos o cambia sus colores.",
                ),
                entry(
                    "setPassword(password) / setPlayerAvatar(id, avatar)",
                    "Cambia la contraseña de la sala o el avatar de un jugador.",
                ),
            ],
        }
    }

    pub fn hook_completions(&self) -> Vec<ScriptCompletion> {
        self.events
            .iter()
            .chain(self.lifecycle.iter())
            .filter_map(signature_to_completion)
            .collect()
    }

    pub fn completions(&self, chain: &str) -> Vec<ScriptCompletion> {
        match chain {
            "ctx" => ctx_completions(),
            "room" | "ctx.room" => room_completions(),
            "player" => player_completions(),
            "scores" => scores_completions(),
            "ctx.room.InputFlags" => input_flags_completions(),
            "ctx.room.CollisionFlags" => collision_flags_completions(),
            "PandaPlugins" => plugin_api_completions(),
            "PandaPlugins.scripts" => scripts_api_completions(),
            "" => top_level_completions(self),
            _ => Vec::new(),
        }
    }

    pub fn highlight(&self, source: &str) -> Vec<HighlightToken> {
        highlight_script(source)
    }

    pub fn key_action(&self, key: &str, modifiers: (bool, bool, bool)) -> Option<EditorAction> {
        let (ctrl, meta, alt) = modifiers;

        if ctrl && !meta && !alt && is_space_key(key) {
            return Some(EditorAction::new(Some(CompletionAction::Show), None));
        }
        if ctrl || meta || alt {
            return None;
        }

        let completion = match key {
            "ArrowDown" => Some(CompletionAction::Move { delta: 1 }),
            "ArrowUp" => Some(CompletionAction::Move { delta: -1 }),
            "Enter" | "Tab" => Some(CompletionAction::Accept),
            "Escape" => Some(CompletionAction::Hide),
            _ => None,
        };

        let text = match key {
            "Enter" => Some(TextAction::Newline),
            "Tab" => Some(TextAction::Indent),
            "Backspace" => Some(TextAction::Backspace),
            _ if key.chars().count() == 1 => {
                let ch = key.chars().next()?;
                if let Some(close) = auto_pair_close(ch) {
                    Some(TextAction::AutoPair { open: ch, close })
                } else if is_closing_char(ch) {
                    Some(TextAction::SkipClosing { ch })
                } else {
                    None
                }
            }
            _ => None,
        };

        if completion.is_none() && text.is_none() {
            None
        } else {
            Some(EditorAction::new(completion, text))
        }
    }
}

fn entry(signature: &str, description: &str) -> ScriptDocEntry {
    ScriptDocEntry {
        signature: signature.into(),
        description: description.into(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompletionKind {
    #[serde(rename = "hook")]
    Hook,
    #[serde(rename = "metodo")]
    Metodo,
    #[serde(rename = "propiedad")]
    Propiedad,
    #[serde(rename = "palabra")]
    Palabra,
    #[serde(rename = "objeto")]
    Objeto,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptCompletion {
    pub label: String,
    pub detail: String,
    pub kind: CompletionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<String>,
}

pub fn signature_to_completion(entry: &ScriptDocEntry) -> Option<ScriptCompletion> {
    let signature = entry.signature.as_str();
    if !signature.ends_with(')') {
        return None;
    }
    let open = signature.find('(')?;
    let label = &signature[..open];
    let mut chars = label.chars();
    let first = chars.next()?;
    if !is_ident_start(first) || !chars.all(is_ident_continue) {
        return None;
    }
    Some(ScriptCompletion {
        label: label.into(),
        params: Some(signature[open + 1..signature.len() - 1].into()),
        detail: "hook".into(),
        kind: CompletionKind::Hook,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionContext {
    pub word: String,
    pub start: usize,
    pub chain: String,
}

pub fn completion_context(text: &str, caret: usize) -> CompletionContext {
    let mut caret = caret.min(text.len());
    while caret > 0 && !text.is_char_boundary(caret) {
        caret -= 1;
    }
    let before = &text[..caret];

    let mut scan = caret;
    while let Some(ch) = before[..scan].chars().next_back() {
        if is_ident_continue(ch) {
            scan -= ch.len_utf8();
        } else {
            break;
        }
    }

    let mut start = scan;
    while start < caret {
        let ch = before[start..].chars().next().unwrap();
        if is_ident_start(ch) {
            break;
        }
        start += ch.len_utf8();
    }
    let word = before[start..caret].to_string();

    let before_word = &before[..start];
    let chain = if before_word.ends_with('.') {

        let raw = &before_word[..before_word.len() - 1];
        let mut skip = 0usize;
        while let Some(ch) = raw[skip..].chars().next() {
            if is_ident_start(ch) {
                break;
            }
            skip += ch.len_utf8();
        }
        let candidate = &raw[skip..];
        let valid = !candidate.is_empty()
            && candidate.split('.').all(|segment| {
                let mut chars = segment.chars();
                chars.next().is_some_and(is_ident_start) && chars.all(is_ident_continue)
            });
        if valid {
            candidate.to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    CompletionContext { word, start, chain }
}

pub fn completion_pool(doc: &ScriptDoc, chain: &str) -> Vec<ScriptCompletion> {
    doc.completions(chain)
}

pub fn filter_completions(pool: &[ScriptCompletion], word: &str) -> Vec<ScriptCompletion> {
    let query = word.to_lowercase();
    let mut matches: Vec<ScriptCompletion> = if query.is_empty() {
        pool.to_vec()
    } else {
        pool.iter()
            .filter(|item| item.label.to_lowercase().starts_with(query.as_str()))
            .cloned()
            .collect()
    };
    matches.truncate(30);
    matches
}

pub fn compute_completions(doc: &ScriptDoc, text: &str, caret: usize) -> Vec<ScriptCompletion> {
    let context = completion_context(text, caret);
    filter_completions(&doc.completions(&context.chain), &context.word)
}

pub fn completion_insert(entry: &ScriptCompletion) -> (String, usize) {
    match entry.kind {
        CompletionKind::Hook => {
            let insert = format!(
                "{}({}) {{\n  \n}}",
                entry.label,
                entry.params.as_deref().unwrap_or("")
            );
            let caret = insert.len() - 2;
            (insert, caret)
        }
        CompletionKind::Metodo => {
            let insert = format!("{}()", entry.label);
            let caret = insert.len() - 1;
            (insert, caret)
        }
        _ => (entry.label.clone(), entry.label.len()),
    }
}

fn completion(label: &str, detail: &str, kind: CompletionKind) -> ScriptCompletion {
    ScriptCompletion {
        label: label.into(),
        detail: detail.into(),
        kind,
        params: None,
    }
}

fn method(label: &str, detail: &str) -> ScriptCompletion {
    completion(label, detail, CompletionKind::Metodo)
}

fn prop(label: &str, detail: &str) -> ScriptCompletion {
    completion(label, detail, CompletionKind::Propiedad)
}

fn object(label: &str, detail: &str) -> ScriptCompletion {
    completion(label, detail, CompletionKind::Objeto)
}

fn keyword(label: &str) -> ScriptCompletion {
    completion(label, "JS", CompletionKind::Palabra)
}

fn keyword_completions() -> Vec<ScriptCompletion> {
    [
        "return",
        "const",
        "let",
        "var",
        "if",
        "else",
        "for",
        "while",
        "function",
        "true",
        "false",
        "null",
        "undefined",
        "typeof",
        "new",
        "Math",
        "JSON",
        "String",
        "Number",
        "parseInt",
        "parseFloat",
        "console",
    ]
    .iter()
    .map(|label| keyword(label))
    .collect()
}

fn top_level_completions(doc: &ScriptDoc) -> Vec<ScriptCompletion> {
    let mut out = vec![
        object("ctx", "contexto"),
        object("room", "API de sala"),
        object("PandaPlugins", "API de plugins"),
        prop("variables", "definición"),
        prop("name", "definición"),
        prop("enabled", "definición"),
    ];
    out.extend(doc.hook_completions());
    out.extend(keyword_completions());
    out
}

fn ctx_completions() -> Vec<ScriptCompletion> {
    vec![
        method("get", "variable"),
        method("set", "variable"),
        prop("values", "variables"),
        prop("storage", "localStorage"),
        prop("room", "API de sala"),
        method("log", "consola"),
        prop("pluginId", "id"),
    ]
}

fn room_completions() -> Vec<ScriptCompletion> {
    vec![
        method("sendAnnouncement", "anuncio"),
        method("getPlayer", "jugador"),
        method("getPlayerList", "jugadores"),
        method("getScores", "marcador"),
        method("getBallPosition", "pelota"),
        method("setPlayerTeam", "equipo"),
        method("setPlayerAdmin", "admin"),
        method("kickPlayer", "expulsar"),
        method("clearBans", "baneos"),
        method("setCustomStadium", "estadio"),
        method("setDefaultStadium", "estadio"),
        method("setTeamsLock", "equipos"),
        method("setTeamColors", "colores"),
        method("startGame", "partido"),
        method("stopGame", "partido"),
        method("pauseGame", "partido"),
        method("setPassword", "sala"),
        method("setPlayerAvatar", "avatar"),
        method("getDiscProperties", "disco"),
        method("setDiscProperties", "disco"),
        method("getPlayerDiscProperties", "disco"),
        method("setPlayerDiscProperties", "disco"),
        prop("available", "estado"),
        prop("InputFlags", "flags"),
        prop("CollisionFlags", "flags"),
    ]
}

fn player_completions() -> Vec<ScriptCompletion> {
    vec![
        prop("id", "número"),
        prop("name", "texto"),
        prop("team", "equipo"),
        prop("admin", "booleano"),
        prop("position", "posición"),
        prop("input", "entrada"),
        prop("avatar", "avatar"),
        prop("country", "país"),
        prop("kickVelocity", "velocidad"),
    ]
}

fn scores_completions() -> Vec<ScriptCompletion> {
    vec![
        prop("red", "rojo"),
        prop("blue", "azul"),
        prop("time", "tiempo"),
        prop("scoreLimit", "límite"),
        prop("timeLimit", "límite"),
    ]
}

fn input_flags_completions() -> Vec<ScriptCompletion> {
    vec![
        prop("up", "flag"),
        prop("down", "flag"),
        prop("left", "flag"),
        prop("right", "flag"),
        prop("kick", "flag"),
    ]
}

fn collision_flags_completions() -> Vec<ScriptCompletion> {
    vec![
        prop("ball", "flag"),
        prop("red", "flag"),
        prop("blue", "flag"),
        prop("redKO", "flag"),
        prop("blueKO", "flag"),
        prop("wall", "flag"),
        prop("all", "flag"),
        prop("kick", "flag"),
        prop("score", "flag"),
        prop("c0", "flag"),
        prop("c1", "flag"),
        prop("c2", "flag"),
        prop("c3", "flag"),
    ]
}

fn plugin_api_completions() -> Vec<ScriptCompletion> {
    vec![
        method("list", "plugins"),
        method("isEnabled", "plugin"),
        method("setEnabled", "plugin"),
        method("getValue", "plugin"),
        method("setValue", "plugin"),
        method("getValues", "plugin"),
        prop("room", "API de sala"),
        prop("scripts", "scripts"),
        method("open", "diálogo"),
        method("close", "diálogo"),
    ]
}

fn scripts_api_completions() -> Vec<ScriptCompletion> {
    vec![method("list", "scripts")]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScriptHookKind {

    Lifecycle,

    VariableChange,

    RoomEvent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptHook {
    pub name: String,
    pub kind: ScriptHookKind,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptDefinition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<PluginVariable>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<ScriptHook>,
}

const LIFECYCLE_HOOKS: [&str; 3] = ["onLoad", "onEnable", "onDisable"];

pub const ROOM_EVENTS: [PandaRoomEvent; 19] = [
    PandaRoomEvent::OnPlayerBallControlStart,
    PandaRoomEvent::OnPlayerBallControlEnd,
    PandaRoomEvent::OnGameStart,
    PandaRoomEvent::OnGameStop,
    PandaRoomEvent::OnPlayerJoin,
    PandaRoomEvent::OnPlayerLeave,
    PandaRoomEvent::OnPlayerChat,
    PandaRoomEvent::OnPlayerBallKick,
    PandaRoomEvent::OnTeamGoal,
    PandaRoomEvent::OnTeamVictory,
    PandaRoomEvent::OnPlayerAdminChange,
    PandaRoomEvent::OnPlayerTeamChange,
    PandaRoomEvent::OnPlayerKicked,
    PandaRoomEvent::OnPositionsReset,
    PandaRoomEvent::OnStadiumChange,
    PandaRoomEvent::OnGamePause,
    PandaRoomEvent::OnGameUnpause,
    PandaRoomEvent::OnTeamChange,
    PandaRoomEvent::OnKickRateLimitSet,
];

pub fn sandbox_definition(meta: &SandboxMeta) -> ScriptDefinition {
    let variables = meta
        .variables
        .as_ref()
        .map(|values| {
            values
                .iter()
                .filter_map(|value| serde_json::from_value::<PluginVariable>(value.clone()).ok())
                .collect()
        })
        .unwrap_or_default();

    let hooks = meta
        .hooks
        .iter()
        .filter_map(|name| {
            let kind = if LIFECYCLE_HOOKS.contains(&name.as_str()) {
                ScriptHookKind::Lifecycle
            } else if name == "onVariableChange" {
                ScriptHookKind::VariableChange
            } else if ROOM_EVENTS.iter().any(|event| event.name() == name) {
                ScriptHookKind::RoomEvent
            } else {
                return None;
            };
            Some(ScriptHook {
                name: name.clone(),
                kind,
            })
        })
        .collect();

    ScriptDefinition {
        name: meta.name.clone(),
        enabled: meta.enabled,
        variables,
        hooks,
    }
}

impl ScriptDefinition {

    pub fn room_events(&self) -> Vec<PandaRoomEvent> {
        self.hooks
            .iter()
            .filter(|hook| hook.kind == ScriptHookKind::RoomEvent)
            .filter_map(|hook| {
                ROOM_EVENTS
                    .iter()
                    .copied()
                    .find(|event| event.name() == hook.name)
            })
            .collect()
    }
}

pub fn build_custom_plugin(
    record: &PandaCustomScript,
    definition: &ScriptDefinition,
) -> PandaPlugin {
    let name = if record.name.is_empty() {
        definition
            .name
            .as_deref()
            .filter(|value| !value.is_empty())
            .unwrap_or("Script sin título")
            .to_string()
    } else {
        record.name.clone()
    };

    PandaPlugin {
        id: record.id.clone(),
        name,
        enabled: definition.enabled.unwrap_or(true),
        variables: definition.variables.clone(),
        events: definition.room_events(),
    }
}

pub fn is_host(room_state: &Value) -> bool {
    room_state
        .get("isHost")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub fn escape_script_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HighlightCategory {
    Comment,
    String,
    Number,
    Keyword,
    Function,
    Constant,
    Variable,
    Object,
    Property,
    Type,
    Support,
    Language,
    Operator,
    Plain,
}

impl HighlightCategory {

    pub fn css_class(self) -> &'static str {
        match self {
            Self::Comment => "tok-comment",
            Self::String => "tok-string",
            Self::Number => "tok-number",
            Self::Keyword => "tok-keyword",
            Self::Function => "tok-function",
            Self::Constant => "tok-constant",
            Self::Variable => "tok-variable",
            Self::Object => "tok-object",
            Self::Property => "tok-property",
            Self::Type => "tok-type",
            Self::Support => "tok-support",
            Self::Language => "tok-language",
            Self::Operator => "tok-operator",
            Self::Plain => "",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HighlightToken {
    pub start: usize,
    pub end: usize,
    pub category: HighlightCategory,
    pub text: String,
}

const SCRIPT_KEYWORDS: &[&str] = &[
    "return",
    "const",
    "let",
    "var",
    "function",
    "if",
    "else",
    "for",
    "while",
    "do",
    "switch",
    "case",
    "break",
    "continue",
    "new",
    "typeof",
    "instanceof",
    "in",
    "of",
    "try",
    "catch",
    "finally",
    "throw",
    "class",
    "extends",
    "async",
    "await",
    "yield",
    "delete",
    "void",
    "with",
    "debugger",
    "export",
    "import",
    "default",
    "from",
    "as",
    "static",
];

const SCRIPT_LANGUAGE_WORDS: &[&str] = &["this", "super"];

const SCRIPT_CONSTANTS: &[&str] = &["true", "false", "null", "undefined", "NaN", "Infinity"];

const SCRIPT_BUILTINS: &[&str] = &[
    "Math",
    "JSON",
    "console",
    "Object",
    "Array",
    "String",
    "Number",
    "Boolean",
    "Date",
    "RegExp",
    "Promise",
    "Error",
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "Intl",
    "Reflect",
    "Symbol",
    "BigInt",
    "localStorage",
    "window",
    "document",
    "globalThis",
    "PandaPlugins",
];

const SCRIPT_SUPPORT_FUNCTIONS: &[&str] = &[
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
    "setTimeout",
    "clearTimeout",
    "setInterval",
    "clearInterval",
    "encodeURIComponent",
    "decodeURIComponent",
    "structuredClone",
];

const SCRIPT_OPERATOR_CHARS: &str = "=+-*/%<>!&|^~?";

pub fn highlight_script(source: &str) -> Vec<HighlightToken> {
    let mut tokens = Vec::new();
    let mut i = 0usize;

    while let Some(ch) = char_at(source, i) {
        let next = char_at(source, i + ch.len_utf8());

        if ch == '/' && next == Some('/') {
            let end = source[i..]
                .find('\n')
                .map_or(source.len(), |offset| i + offset);
            push(&mut tokens, source, HighlightCategory::Comment, i, end);
            i = end;
            continue;
        }

        if ch == '/' && next == Some('*') {
            let end = source[i + 2..]
                .find("*/")
                .map_or(source.len(), |offset| i + 2 + offset + 2);
            push(&mut tokens, source, HighlightCategory::Comment, i, end);
            i = end;
            continue;
        }

        if matches!(ch, '"' | '\'' | '`') {
            let mut end = i + ch.len_utf8();
            while let Some(current) = char_at(source, end) {
                if current == '\\' {
                    end += current.len_utf8();
                    if let Some(escaped) = char_at(source, end) {
                        end += escaped.len_utf8();
                    }
                    continue;
                }
                if current == ch {
                    end += current.len_utf8();
                    break;
                }
                if ch != '`' && current == '\n' {
                    break;
                }
                end += current.len_utf8();
            }
            push(&mut tokens, source, HighlightCategory::String, i, end);
            i = end;
            continue;
        }

        if ch.is_ascii_digit() || (ch == '.' && next.is_some_and(|c| c.is_ascii_digit())) {
            if let Some(end) = scan_number(source, i) {
                push(&mut tokens, source, HighlightCategory::Number, i, end);
                i = end;
                continue;
            }
        }

        if is_ident_start(ch) {
            let mut end = i + ch.len_utf8();
            while let Some(current) = char_at(source, end) {
                if is_ident_continue(current) {
                    end += current.len_utf8();
                } else {
                    break;
                }
            }
            let word = &source[i..end];
            let prev = source[..i].chars().next_back();
            let after = char_at(source, end);
            let category = if SCRIPT_KEYWORDS.contains(&word) {
                HighlightCategory::Keyword
            } else if SCRIPT_LANGUAGE_WORDS.contains(&word) {
                HighlightCategory::Language
            } else if SCRIPT_CONSTANTS.contains(&word) {
                HighlightCategory::Constant
            } else if SCRIPT_BUILTINS.contains(&word) {
                HighlightCategory::Type
            } else if SCRIPT_SUPPORT_FUNCTIONS.contains(&word) {
                HighlightCategory::Support
            } else if after == Some('(') {
                HighlightCategory::Function
            } else if prev == Some('.') {
                HighlightCategory::Property
            } else if after == Some('.') {
                HighlightCategory::Object
            } else {
                HighlightCategory::Variable
            };
            push(&mut tokens, source, category, i, end);
            i = end;
            continue;
        }

        if SCRIPT_OPERATOR_CHARS.contains(ch) {
            let mut end = i + ch.len_utf8();
            while let Some(current) = char_at(source, end) {
                if SCRIPT_OPERATOR_CHARS.contains(current) {
                    end += current.len_utf8();
                } else {
                    break;
                }
            }
            let category = if source[i..end].contains('=') {
                HighlightCategory::Operator
            } else {
                HighlightCategory::Plain
            };
            push(&mut tokens, source, category, i, end);
            i = end;
            continue;
        }

        let end = i + ch.len_utf8();
        push(&mut tokens, source, HighlightCategory::Plain, i, end);
        i = end;
    }

    tokens
}

fn char_at(source: &str, index: usize) -> Option<char> {
    source.get(index..)?.chars().next()
}

fn push(
    tokens: &mut Vec<HighlightToken>,
    source: &str,
    category: HighlightCategory,
    start: usize,
    end: usize,
) {
    tokens.push(HighlightToken {
        start,
        end,
        category,
        text: source[start..end].to_string(),
    });
}

fn scan_number(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut i = start;
    let first = *bytes.get(i)?;

    if first == b'0' {
        if matches!(bytes.get(i + 1).copied(), Some(b'x' | b'X')) {
            i += 2;
            let digits = i;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            if i == digits {
                return None;
            }
            return Some(optional_bigint(bytes, i));
        }
        if matches!(bytes.get(i + 1).copied(), Some(b'b' | b'B')) {
            i += 2;
            let digits = i;
            while i < bytes.len() && matches!(bytes[i], b'0' | b'1') {
                i += 1;
            }
            if i == digits {
                return None;
            }
            return Some(optional_bigint(bytes, i));
        }
        if matches!(bytes.get(i + 1).copied(), Some(b'o' | b'O')) {
            i += 2;
            let digits = i;
            while i < bytes.len() && matches!(bytes[i], b'0'..=b'7') {
                i += 1;
            }
            if i == digits {
                return None;
            }
            return Some(optional_bigint(bytes, i));
        }
    }

    if first == b'.' {
        i += 1;
        let digits = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits {
            return None;
        }
    } else {
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if bytes.get(i).copied() == Some(b'.') {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
    }

    if matches!(bytes.get(i).copied(), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(bytes.get(j).copied(), Some(b'+' | b'-')) {
            j += 1;
        }
        let digits = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > digits {
            i = j;
        }
    }

    Some(optional_bigint(bytes, i))
}

fn optional_bigint(bytes: &[u8], mut end: usize) -> usize {
    if bytes.get(end).copied() == Some(b'n') {
        end += 1;
    }
    end
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "action")]
pub enum CompletionAction {

    Show,

    Move { delta: i8 },

    Accept,

    Hide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "action")]
pub enum TextAction {

    AutoPair { open: char, close: char },

    SkipClosing { ch: char },

    Backspace,

    Newline,

    Indent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorAction {

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion: Option<CompletionAction>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<TextAction>,
}

impl EditorAction {
    pub fn new(completion: Option<CompletionAction>, text: Option<TextAction>) -> Self {
        Self { completion, text }
    }
}

fn is_space_key(key: &str) -> bool {
    matches!(key, " " | "Space" | "Spacebar")
}

pub fn auto_pair_close(ch: char) -> Option<char> {
    match ch {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '"' => Some('"'),
        '\'' => Some('\''),
        '`' => Some('`'),
        _ => None,
    }
}

pub fn is_auto_pair(before: char, after: char) -> bool {
    auto_pair_close(before) == Some(after)
}

pub fn is_closing_char(ch: char) -> bool {
    matches!(ch, ')' | ']' | '}' | '"' | '\'' | '`')
}

pub fn newline_insert(prefix: &str, before: Option<char>, after: Option<char>) -> (String, usize) {
    let indent_len = prefix
        .bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count();
    let indent = &prefix[..indent_len];
    let opens = matches!(before, Some('{' | '[' | '('));

    if opens && before.zip(after).is_some_and(|(b, a)| is_auto_pair(b, a)) {
        let inner = format!("{indent}  ");
        let insert = format!("\n{inner}\n{indent}");
        let caret = 1 + inner.len();
        (insert, caret)
    } else {
        let next_indent = if opens {
            format!("{indent}  ")
        } else {
            indent.to_string()
        };
        let insert = format!("\n{next_indent}");
        let caret = 1 + next_indent.len();
        (insert, caret)
    }
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || ch == '$'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'
}

