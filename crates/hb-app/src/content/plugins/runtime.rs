use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{json, Value};

use super::sandbox::{NativeSandbox, NativeSandboxHost};
use super::scripts::{
    self, CompletionAction, EditorAction, ScriptCompletion, ScriptDoc, TextAction,
};
use crate::content::plugins::builtin;
use crate::content::plugins::registry::PluginRegistry;
use crate::content::plugins::types::{PandaCustomScript, PandaPlugin, PluginValue};
use crate::ui::plugins_view::{GuideLine, Page, Pane, PluginsUiAction};
use std::ops::Range;
use std::sync::LazyLock;
static DOC: LazyLock<ScriptDoc> = LazyLock::new(ScriptDoc::new);
const STARTER: &str = "return {\n  onLoad(ctx) {\n    ctx.log(\"Hola, sala\");\n  }\n};";

struct LoadedScript {
    id: String,
    sandbox: NativeSandbox,
}

pub struct PluginsRuntime {
    registry: Arc<Mutex<PluginRegistry>>,
    pub visible: bool,
    pub selected: usize,
    pub page: Page,
    pub first: [usize; 4],
    pub(crate) guide: Option<(u32, Vec<GuideLine>)>,
    pub value_draft: Option<(usize, String)>,
    pub select_field: bool,
    pub editing_id: Option<String>,
    pub new_draft: bool,
    drag_anchor: Option<usize>,
    pub editor_name: String,
    pub editor_code: String,
    pub code_top: usize,
    pub code_left: usize,
    pub line_starts: Vec<usize>,
    pub tokens: Vec<scripts::HighlightToken>,
    code_dirty: bool,
    reveal_caret: bool,
    anchor: Option<usize>,

    pub editor_caret: usize,

    pub completion_open: bool,
    pub completion_items: Vec<ScriptCompletion>,
    pub completion_index: usize,
    pub notice: Option<String>,

    sandboxes: Vec<Arc<LoadedScript>>,

    pub(crate) pending_actions: Vec<Value>,

    host_room: Option<Arc<Value>>,
}

impl std::fmt::Debug for PluginsRuntime {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PluginsRuntime")
            .field("visible", &self.visible)
            .field("selected", &self.selected)
            .field("scripts", &self.sandboxes.len())
            .finish()
    }
}

impl Default for PluginsRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginsRuntime {

    pub fn new() -> Self {
        Self::from_registry(PluginRegistry::load())
    }

    pub(crate) fn from_registry(mut registry: PluginRegistry) -> Self {

        registry.plugins = builtin::builtin_plugins();
        for i in 0..registry.custom_scripts.len() {
            let plugin =
                scripts::build_custom_plugin(&registry.custom_scripts[i], &Default::default());
            registry.register(plugin);
        }
        Self {
            registry: Arc::new(Mutex::new(registry)),
            visible: false,
            selected: 0,
            page: Page::Catalog,
            first: [0; 4],
            guide: None,
            value_draft: None,
            select_field: false,
            editing_id: None,
            new_draft: false,
            drag_anchor: None,
            editor_name: String::new(),
            editor_code: String::new(),
            code_top: 0,
            code_left: 0,
            line_starts: vec![0],
            tokens: vec![],
            code_dirty: true,
            reveal_caret: true,
            anchor: None,
            editor_caret: 0,
            completion_open: false,
            completion_items: Vec::new(),
            completion_index: 0,
            notice: None,
            sandboxes: Vec::new(),
            pending_actions: Vec::new(),
            host_room: None,
        }
    }

    pub fn catalog(&self) -> MutexGuard<'_, PluginRegistry> {
        self.registry.lock().expect("plugin registry")
    }

    pub fn editing(&self) -> bool {
        self.page == Page::Editor
    }

    pub fn open(&mut self) {
        self.visible = true;
    }

    pub fn can_manage(&self) -> bool {
        self.host_room.is_some()
    }

    pub(crate) fn set_room(&mut self, room: &Value) {
        if !scripts::is_host(room) {
            if self.can_manage() {
                self.leave_room();
            }
            return;
        }
        let room = Arc::new(room.clone());
        if self.host_room.replace(room.clone()).is_none() {
            self.load_host_plugins();
        } else {
            for loaded in &self.sandboxes {
                if let Some(host) = loaded.sandbox.host() {
                    if let Ok(mut host) = host.lock() {
                        host.set_room(room.clone());
                    }
                }
            }
        }
    }

    pub(crate) fn leave_room(&mut self) {
        self.host_room = None;

        self.sandboxes.clear();
        self.pending_actions.clear();
        self.value_draft = None;
        self.select_field = false;
        self.notice = None;
        if self.editing() {
            self.leave_editor();
        }
    }

    fn host(&self, id: &str) -> NativeSandboxHost {
        let room = self
            .host_room
            .as_ref()
            .expect("scripts require an owned room");
        NativeSandboxHost::new(id, self.registry.clone(), room.clone())
    }

    fn compile(&self, script: &PandaCustomScript) -> Result<(PandaPlugin, NativeSandbox), String> {
        let sandbox = NativeSandbox::new(&script.code, self.host(&script.id))?;
        let plugin =
            scripts::build_custom_plugin(script, &scripts::sandbox_definition(&sandbox.meta));
        super::registry::validate_plugin(&plugin)?;
        Ok((plugin, sandbox))
    }

    fn enabled(&self, plugin: &PandaPlugin) -> bool {
        self.catalog()
            .state
            .get(&plugin.id)
            .map_or(plugin.enabled, |s| s.enabled)
    }

    fn activate(&mut self, id: String, sandbox: NativeSandbox) {
        for hook in ["onLoad", "onEnable"] {
            if let Err(e) = sandbox.call_hook(hook, &[]) {
                self.notice = Some(format!("{id}: {e}"));
            }
        }
        self.sandboxes.push(Arc::new(LoadedScript { id, sandbox }));
        self.collect_actions();
    }

    fn stop(&mut self, id: &str) {
        if let Some(i) = self.sandboxes.iter().position(|s| s.id == id) {
            let _ = self.sandboxes[i].sandbox.call_hook("onDisable", &[]);
            self.collect_actions();
            self.sandboxes.remove(i);
        }
    }

    fn load_enabled(&mut self, id: &str) -> Result<(), String> {
        let record = self
            .catalog()
            .custom_scripts
            .iter()
            .find(|s| s.id == id)
            .cloned();
        let sandbox = if let Some(record) = record {
            self.compile(&record)?.1
        } else {
            let code = format!(
                "return PandaBuiltins.BUILTIN_PLUGINS.find(p => p.id === {});",
                json!(id)
            );
            NativeSandbox::new_with_prelude(
                &code,
                include_str!("builtin_bundle.js"),
                self.host(id),
            )?
        };
        self.activate(id.into(), sandbox);
        Ok(())
    }

    fn load_host_plugins(&mut self) {
        debug_assert!(self.sandboxes.is_empty() && self.can_manage());
        let builtins = builtin::builtin_plugins();
        self.catalog().plugins = builtins.clone();
        for p in builtins {
            if self.enabled(&p) {
                if let Err(e) = self.load_enabled(&p.id) {
                    self.notice = Some(e);
                }
            }
        }
        let records = self.catalog().custom_scripts.clone();
        for record in records {
            match self.compile(&record) {
                Ok((plugin, sandbox)) => {
                    let enabled = self.enabled(&plugin);
                    let registered = self.catalog().register(plugin);
                    if registered && enabled {
                        self.activate(record.id, sandbox);
                    }
                }
                Err(e) => self.notice = Some(format!("{}: {e}", record.name)),
            }
        }
    }

    pub fn call_hook(&mut self, name: &str, args: &[Value], room: &Value) {
        self.set_room(room);
        for loaded in &self.sandboxes {
            if let Err(error) = loaded.sandbox.call_hook(name, args) {
                self.notice = Some(format!("{}: {error}", loaded.id));
            }
        }
        self.collect_actions();
    }

    pub fn call_hook_result(
        &mut self,
        name: &str,
        args: &[Value],
        room: &Value,
    ) -> Vec<Option<Value>> {
        self.set_room(room);
        let mut errors = Vec::new();
        let results = self
            .sandboxes
            .iter()
            .map(|loaded| match loaded.sandbox.call_hook(name, args) {
                Ok(value) => Some(value.unwrap_or(Value::Bool(true))),
                Err(error) => {
                    errors.push(format!("{}: {error}", loaded.id));
                    Some(Value::Bool(true))
                }
            })
            .collect();
        if let Some(error) = errors.into_iter().next() {
            self.notice = Some(error);
        }
        self.collect_actions();
        results
    }

    pub fn tick(&mut self) {
        for loaded in &self.sandboxes {
            loaded.sandbox.tick();
        }
        self.collect_actions();
    }

    fn collect_actions(&mut self) {
        for loaded in &self.sandboxes {
            if let Some(host) = loaded.sandbox.host() {
                if let Ok(host) = host.lock() {
                    if let Ok(mut actions) = host.actions().lock() {
                        self.pending_actions.append(&mut actions);
                    }
                }
            }
        }
    }

    pub fn take_actions(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.pending_actions)
    }

    fn hide_completions(&mut self) {
        self.completion_open = false;
        self.completion_items.clear();
        self.completion_index = 0;
    }

    fn show_completions(&mut self) {
        let items = scripts::compute_completions(&DOC, &self.editor_code, self.editor_caret);
        if items.is_empty() {
            self.hide_completions();
            return;
        }
        self.completion_items = items;
        self.completion_index = 0;
        self.completion_open = true;
    }

    fn refresh_completions(&mut self, inserted: Option<char>) {
        let keeps_word =
            inserted.is_some_and(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$' | '.'));
        if keeps_word {
            self.show_completions();
        } else {
            self.hide_completions();
        }
    }

    fn move_completion(&mut self, delta: i8) {
        if self.completion_items.is_empty() {
            return;
        }
        let len = self.completion_items.len() as i32;
        let current = self.completion_index as i32;
        self.completion_index = (current + delta as i32).rem_euclid(len) as usize;
    }

    fn apply_completion(&mut self, index: usize) {
        let Some(entry) = self.completion_items.get(index).cloned() else {
            return;
        };
        let context = scripts::completion_context(&self.editor_code, self.editor_caret);
        let (insert, offset) = scripts::completion_insert(&entry);
        self.replace_code(context.start, self.editor_caret, &insert, offset);
        self.hide_completions();
    }

    fn insert_code(&mut self, text: &str, caret_offset: usize) {
        let caret = self.editor_caret.min(self.editor_code.len());
        let range = self.selection().unwrap_or(caret..caret);
        self.replace_code(range.start, range.end, text, caret_offset);
    }

    fn replace_code(&mut self, start: usize, end: usize, text: &str, caret_offset: usize) {
        let start = start.min(self.editor_code.len());
        let end = end.min(self.editor_code.len()).max(start);
        self.anchor = None;
        self.reveal_caret = true;
        self.code_dirty = true;
        self.editor_code.replace_range(start..end, text);
        self.editor_caret = (start + caret_offset).min(self.editor_code.len());
    }

    fn backspace_code(&mut self) {
        let caret = self.editor_caret;
        if caret == 0 {
            return;
        }
        let before = self.editor_code[..caret].chars().next_back().unwrap();
        let after = self.editor_code[caret..].chars().next();
        let remove_after = scripts::is_auto_pair(before, after.unwrap_or('\0')) && after.is_some();
        self.replace_code(
            caret - before.len_utf8(),
            caret + usize::from(remove_after),
            "",
            0,
        );
    }

    pub fn type_code_char(&mut self, ch: char) {
        if !self.editing()
            || ch.is_control()
            || self.editor_code.len() >= 512 * 1024 && self.selection().is_none()
        {
            return;
        }
        self.delete_selection();
        let action = DOC.key_action(&ch.to_string(), (false, false, false));
        if let Some(EditorAction {
            text: Some(text), ..
        }) = action
        {
            self.apply_text_action(text);
        } else {
            self.insert_code(&ch.to_string(), ch.len_utf8());
        }
        let inserted = if scripts::auto_pair_close(ch).is_some() {
            None
        } else {
            Some(ch)
        };
        self.refresh_completions(inserted);
    }

    fn apply_text_action(&mut self, action: TextAction) {
        match action {
            TextAction::AutoPair { open, close } => {
                let caret = self.editor_caret;
                if open == close && self.editor_code[caret..].starts_with(close) {
                    self.editor_caret += close.len_utf8();
                } else {
                    let insert = format!("{open}{close}");
                    self.insert_code(&insert, open.len_utf8());
                }
            }
            TextAction::SkipClosing { ch } => {
                if self.editor_code[self.editor_caret..].chars().next() == Some(ch) {
                    self.editor_caret += ch.len_utf8();
                } else {
                    self.insert_code(&ch.to_string(), ch.len_utf8());
                }
            }
            TextAction::Backspace => self.backspace_code(),
            TextAction::Newline => {
                let caret = self.editor_caret;
                let line_start = self.editor_code[..caret].rfind('\n').map_or(0, |at| at + 1);
                let prefix = &self.editor_code[line_start..caret];
                let before = self.editor_code[..caret].chars().next_back();
                let after = self.editor_code[caret..].chars().next();
                let (insert, offset) = scripts::newline_insert(prefix, before, after);
                self.insert_code(&insert, offset);
            }
            TextAction::Indent => self.insert_code("  ", 2),
        }
    }

    pub(crate) fn caret_grid(&self) -> (usize, usize) {
        if self.code_dirty {
            return grid_position(&self.editor_code, self.editor_caret);
        }
        let r = self
            .line_starts
            .partition_point(|&i| i <= self.editor_caret)
            - 1;
        let line = &self.editor_code[self.line_starts[r]..self.editor_caret];
        (r, line.chars().map(|c| if c == '\t' { 2 } else { 1 }).sum())
    }

    fn move_caret_vertical(&mut self, delta: isize) {
        let (line, col) = self.caret_grid();
        let target = (line as isize + delta).max(0) as usize;
        self.editor_caret = caret_from_grid(&self.editor_code, target, col);
    }

    pub fn editor_key(&mut self, key: &str, ctrl: bool) -> bool {
        if !self.editing() {
            return false;
        }
        self.reveal_caret = true;
        if matches!(key, "Backspace" | "Delete") && self.delete_selection() {
            return true;
        }
        let action = DOC.key_action(key, (ctrl, false, false));
        if let Some(action) = action {
            if let Some(completion) = action.completion {
                match completion {
                    CompletionAction::Show => {
                        self.show_completions();
                        return true;
                    }
                    CompletionAction::Move { delta } if self.completion_open => {
                        self.move_completion(delta);
                        return true;
                    }
                    CompletionAction::Accept if self.completion_open => {
                        let index = self.completion_index;
                        self.apply_completion(index);
                        return true;
                    }
                    CompletionAction::Hide if self.completion_open => {
                        self.hide_completions();
                        return true;
                    }
                    _ => {}
                }
            }
            if let Some(text) = action.text {
                self.apply_text_action(text);
                self.refresh_completions(None);
                return true;
            }
        }

        match key {
            "Delete" => {
                if let Some(ch) = self.editor_code[self.editor_caret..].chars().next() {
                    self.replace_code(self.editor_caret, self.editor_caret + ch.len_utf8(), "", 0);
                }
                self.hide_completions();
                true
            }
            "Home" => {
                self.editor_caret = if ctrl {
                    0
                } else {
                    self.editor_code[..self.editor_caret]
                        .rfind('\n')
                        .map_or(0, |p| p + 1)
                };
                true
            }
            "End" => {
                self.editor_caret = if ctrl {
                    self.editor_code.len()
                } else {
                    self.editor_code[self.editor_caret..]
                        .find('\n')
                        .map_or(self.editor_code.len(), |p| self.editor_caret + p)
                };
                true
            }
            "ArrowLeft" => {
                let caret = self.editor_caret;
                if caret > 0 {
                    let before = self.editor_code[..caret].chars().next_back().unwrap();
                    self.editor_caret = caret - before.len_utf8();
                }
                true
            }
            "ArrowRight" => {
                let caret = self.editor_caret;
                if let Some(ch) = self.editor_code[caret..].chars().next() {
                    self.editor_caret = caret + ch.len_utf8();
                }
                true
            }
            "ArrowUp" => {
                self.move_caret_vertical(-1);
                true
            }
            "ArrowDown" => {
                self.move_caret_vertical(1);
                true
            }
            _ => false,
        }
    }

    pub fn click_code(&mut self, line: usize, col: usize) {
        self.anchor = None;
        self.editor_caret = caret_from_grid(&self.editor_code, line, col);
        self.drag_anchor = Some(self.editor_caret);
        self.hide_completions();
    }

    pub fn dragging_code(&self) -> bool {
        self.drag_anchor.is_some()
    }
    pub fn drag_code(&mut self, target: Option<(usize, usize)>) {
        match (self.drag_anchor, target) {
            (Some(anchor), Some((line, col))) => {
                self.editor_caret = caret_from_grid(&self.editor_code, line, col);
                self.anchor = Some(anchor);
            }
            (_, None) => self.drag_anchor = None,
            _ => (),
        }
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.editor_caret = self.editor_code.len();
        self.reveal_caret = true;
        self.hide_completions();
    }

    pub fn extend_selection(&mut self, shift: bool) {
        if shift {
            self.anchor.get_or_insert(self.editor_caret);
        } else {
            self.anchor = None;
        }
    }

    pub fn selection(&self) -> Option<Range<usize>> {
        let a = self.anchor?;
        let b = self.editor_caret;
        (a != b).then(|| a.min(b)..a.max(b))
    }

    pub fn delete_selection(&mut self) -> bool {
        if let Some(r) = self.selection() {
            self.replace_code(r.start, r.end, "", 0);
            self.hide_completions();
            true
        } else {
            false
        }
    }

    pub fn paste_code(&mut self, text: &str) {
        if self.editor_code.len() - self.selection().map_or(0, |r| r.len()) + text.len()
            > 512 * 1024
        {
            self.notice = Some("El código supera los 512 KiB.".into());
            return;
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.insert_code(&text, text.len());
        self.hide_completions();
    }

    pub fn fit_code(&mut self, rows: usize, cols: usize) {
        if self.code_dirty {
            self.line_starts.clear();
            self.line_starts.push(0);
            self.line_starts
                .extend(self.editor_code.match_indices('\n').map(|(i, _)| i + 1));
            self.tokens = scripts::highlight_script(&self.editor_code);
            self.code_dirty = false;
        }
        self.code_top = self
            .code_top
            .min(self.line_starts.len().saturating_sub(rows));
        if self.reveal_caret {
            let (r, c) = self.caret_grid();
            self.code_top = self.code_top.clamp((r + 1).saturating_sub(rows), r);
            self.code_left = self.code_left.clamp((c + 1).saturating_sub(cols), c);
            self.reveal_caret = false;
        }
    }

    pub fn scroll(&mut self, pane: Pane, delta: isize, max: usize) {
        let first = match pane {
            Pane::Code => &mut self.code_top,
            _ => &mut self.first[pane as usize],
        };
        *first = (*first).min(max).saturating_add_signed(delta).min(max);
    }

    pub fn apply(&mut self, action: PluginsUiAction) {
        use PluginsUiAction as A;
        if action.requires_host() && !self.can_manage() {
            return;
        }
        match action {
            A::CopyExample => crate::platform::clipboard_set(scripts::GOAL_EXAMPLE),
            A::Close if !self.editing() => {
                self.visible = false;
                self.value_draft = None;
            }
            A::Close | A::CancelEditor => self.leave_editor(),
            A::Page(page) if !self.editing() && page != Page::Editor => {
                self.page = page;
                self.value_draft = None;
                self.notice = None;
            }
            A::Page(_) => (),
            A::Select(index) => {
                self.selected = index;
                self.page = Page::Detail;
                self.first[Pane::Variables as usize] = 0;
                self.value_draft = None;
                self.notice = None;
            }
            A::Toggle(index, enabled) => {
                let id = self.catalog().plugins.get(index).map(|p| p.id.clone());
                if let Some(id) = id {
                    let result = self.catalog().try_set_enabled(&id, enabled);
                    if let Err(e) = result {
                        self.notice = Some(e);
                        return;
                    }
                    self.notice = None;
                    if !enabled {
                        self.stop(&id);
                    } else if !self.sandboxes.iter().any(|s| s.id == id) {
                        if let Err(e) = self.load_enabled(&id) {
                            self.catalog().set_enabled(&id, false);
                            self.notice = Some(e);
                        }
                    }
                }
            }
            A::SetValue { plugin, key, value } => {
                let id = self.catalog().plugins.get(plugin).map(|p| p.id.clone());
                if let Some(id) = id {
                    let result = self.catalog().try_set_value(&id, &key, value);
                    if let Err(e) = result {
                        self.notice = Some(e);
                        return;
                    }
                    self.notice = None;
                    let value = self.catalog().get_value(&id, &key);
                    if let Some(loaded) = self.sandboxes.iter().find(|s| s.id == id) {
                        let _ = loaded
                            .sandbox
                            .call_hook("onVariableChange", &[json!(key), json!(value)]);
                    }
                    self.collect_actions();
                }
            }
            A::EditValue(i) => {
                let value = {
                    let r = self.catalog();
                    r.plugins
                        .get(self.selected)
                        .and_then(|p| p.variables.get(i).and_then(|v| r.get_value(&p.id, v.key())))
                };
                if let Some(v) = value {
                    self.value_draft = Some((
                        i,
                        match v {
                            PluginValue::String(s) => s,
                            PluginValue::Null => String::new(),
                            v => json!(v).to_string(),
                        },
                    ));
                    self.select_field = true;
                }
            }
            A::CommitValue => {
                if let Some((i, text)) = self.value_draft.take() {
                    let key = self
                        .catalog()
                        .plugins
                        .get(self.selected)
                        .and_then(|p| p.variables.get(i))
                        .map(|v| v.key().to_owned());
                    if let Some(key) = key {
                        self.apply(A::SetValue {
                            plugin: self.selected,
                            key,
                            value: PluginValue::String(text),
                        });
                    }
                }
            }
            A::NewScript => self.start_editor(None),
            A::EditScript(i) => {
                let script = self.catalog().custom_scripts.get(i).cloned();
                if let Some(script) = script {
                    self.start_editor(Some(script));
                }
            }
            A::DeleteScript(i) => {
                let id = self.catalog().custom_scripts.get(i).map(|s| s.id.clone());
                if let Some(id) = id {
                    let result = self.catalog().remove_custom_script(&id);
                    match result {
                        Ok(()) => self.stop(&id),
                        Err(e) => self.notice = Some(e),
                    }
                }
            }
            A::SaveScript if self.editing() => match self.save_editor() {
                Ok(()) => self.leave_editor(),
                Err(e) => self.notice = Some(e),
            },
            A::SaveScript => (),
            A::FocusName => {
                self.select_field = false;
                self.hide_completions();
            }
            A::FocusCode => self.reveal_caret = true,
            A::Scroll(pane, delta, max) => self.scroll(pane, delta, max),
            A::ApplyCompletion(index) => self.apply_completion(index),
            A::ClickCode { line, col } => self.click_code(line, col),
        }
    }

    fn save_editor(&mut self) -> Result<(), String> {
        if self.editor_name.trim().is_empty() {
            return Err("Falta el nombre del script.".into());
        }
        let record = PandaCustomScript {
            id: self.editing_id.clone().expect("open script has a draft id"),
            name: self.editor_name.trim().into(),
            code: self.editor_code.clone(),
        };
        let (plugin, sandbox) = self.compile(&record)?;
        self.catalog().store_script(record)?;
        self.stop(&plugin.id);
        let enabled = self.enabled(&plugin);
        let id = plugin.id.clone();
        {
            let mut r = self.catalog();
            if let Some(slot) = r.plugins.iter_mut().find(|p| p.id == id) {
                *slot = plugin;
            } else {
                r.register(plugin);
            }
        }
        if enabled {
            self.activate(id, sandbox);
        }
        Ok(())
    }

    fn leave_editor(&mut self) {
        self.page = Page::Scripts;
        self.editing_id = None;
        self.drag_anchor = None;
        self.notice = None;
        self.hide_completions();
    }

    fn start_editor(&mut self, script: Option<PandaCustomScript>) {
        self.page = Page::Editor;
        self.value_draft = None;
        self.notice = None;
        self.new_draft = script.is_none();
        self.drag_anchor = None;
        self.editing_id = Some(
            script
                .as_ref()
                .map_or_else(super::registry::new_script_id, |s| s.id.clone()),
        );
        (self.editor_name, self.editor_code) =
            script.map_or_else(|| (String::new(), STARTER.into()), |s| (s.name, s.code));
        self.editor_caret = 0;
        self.anchor = None;
        self.select_field = false;
        self.code_top = 0;
        self.code_left = 0;
        self.code_dirty = true;
        self.reveal_caret = true;
        self.hide_completions();
    }
}

pub(crate) fn grid_position(text: &str, offset: usize) -> (usize, usize) {
    let mut line = 0usize;
    let mut col = 0usize;
    for ch in text[..offset.min(text.len())].chars() {
        match ch {
            '\n' => {
                line += 1;
                col = 0;
            }
            '\t' => col += 2,
            _ => col += 1,
        }
    }
    (line, col)
}

fn caret_from_grid(text: &str, target_line: usize, target_col: usize) -> usize {
    let mut line = 0usize;
    let mut col = 0usize;
    let mut offset = 0usize;
    for ch in text.chars() {
        if line == target_line && col >= target_col {
            return offset;
        }
        match ch {
            '\n' => {
                if line == target_line {
                    return offset;
                }
                line += 1;
                col = 0;
            }
            '\t' => col += 2,
            _ => col += 1,
        }
        offset += ch.len_utf8();
    }
    if line == target_line {
        text.len()
    } else {
        offset
    }
}

