use serde_json::Value;
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use super::types::*;

const STORAGE_KEY: &str = "plugins-v1.json";
const CUSTOM_SCRIPTS_KEY: &str = "custom-scripts-v1.json";

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn read_json(path: std::path::PathBuf) -> Value {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

fn nonempty(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?.trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn load_state(dir: &std::path::Path) -> StoredState {
    let Value::Object(map) = read_json(dir.join(STORAGE_KEY)) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for (id, value) in map {
        let Some(enabled) = value.get("enabled").and_then(Value::as_bool) else {
            continue;
        };
        let mut values = BTreeMap::new();
        if let Some(Value::Object(saved)) = value.get("values") {
            for (key, raw) in saved {
                if let Ok(parsed) = serde_json::from_value::<PluginValue>(raw.clone()) {
                    values.insert(key.clone(), parsed);
                }
            }
        }
        out.insert(id, StoredPluginState { enabled, values });
    }
    out
}

fn load_custom_scripts(dir: &std::path::Path) -> Vec<PandaCustomScript> {
    let Value::Array(items) = read_json(dir.join(CUSTOM_SCRIPTS_KEY)) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let id = nonempty(item.get("id"))?;
            let code = item.get("code")?.as_str()?.to_string();
            Some(PandaCustomScript {
                id,
                name: nonempty(item.get("name")).unwrap_or_else(|| "Script sin título".into()),
                code,
            })
        })
        .collect()
}

fn write_json(
    target: std::path::PathBuf,
    data: &(impl serde::Serialize + ?Sized),
) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(target.parent().unwrap())?;
    let tmp = target.with_extension(format!("{}.tmp", new_script_id()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| {
        serde_json::to_writer(&mut file, data)?;
        file.flush()?;
        drop(file);
        std::fs::rename(&tmp, target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

fn base36(mut value: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if value == 0 {
        return "0".into();
    }
    let mut out = Vec::new();
    while value > 0 {
        out.push(DIGITS[(value % 36) as usize] as char);
        value /= 36;
    }
    out.iter().rev().collect()
}

pub fn new_script_id() -> String {
    let mut bytes = [0u8; 3];
    let _ = getrandom::getrandom(&mut bytes);
    format!(
        "custom-{}-{}",
        base36(now_ms() as u64),
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}

pub fn default_value(variable: &PluginVariable) -> PluginValue {
    match variable {
        PluginVariable::Text { default, .. }
        | PluginVariable::Textarea { default, .. }
        | PluginVariable::Color { default, .. } => PluginValue::String(default.clone()),
        PluginVariable::Number { default, .. } => default
            .map(PluginValue::Number)
            .unwrap_or(PluginValue::Null),
        PluginVariable::Range { default, .. } => PluginValue::Number(*default),
        PluginVariable::Boolean { default, .. } => PluginValue::Bool(*default),
        PluginVariable::Select { default, .. } => default.clone(),
    }
}

fn bounds(variable: &PluginVariable) -> (Option<f64>, Option<f64>) {
    match variable {
        PluginVariable::Number { min, max, .. } => (*min, *max),
        PluginVariable::Range { min, max, .. } => (Some(*min), Some(*max)),
        _ => (None, None),
    }
}

pub fn coerce_value(variable: &PluginVariable, raw: &PluginValue) -> PluginValue {
    match variable {
        PluginVariable::Boolean { .. } => match raw {
            PluginValue::Bool(v) => PluginValue::Bool(*v),
            PluginValue::String(v) if v == "true" || v == "1" => PluginValue::Bool(true),
            PluginValue::String(v) if v == "false" || v == "0" => PluginValue::Bool(false),
            PluginValue::Number(v) if *v == 1.0 => PluginValue::Bool(true),
            PluginValue::Number(v) if *v == 0.0 => PluginValue::Bool(false),
            _ => default_value(variable),
        },
        PluginVariable::Number { .. } | PluginVariable::Range { .. } => match raw {
            PluginValue::Null => default_value(variable),
            PluginValue::String(v) if v.is_empty() => default_value(variable),
            PluginValue::Number(v) if v.is_finite() => {
                let (min, max) = bounds(variable);
                PluginValue::Number(max.map_or(*v, |m| v.min(m)).max(min.unwrap_or(f64::MIN)))
            }
            PluginValue::String(v) if v.parse::<f64>().is_ok() => {
                let v = v.parse::<f64>().unwrap();
                let (min, max) = bounds(variable);
                PluginValue::Number(max.map_or(v, |m| v.min(m)).max(min.unwrap_or(f64::MIN)))
            }
            _ => default_value(variable),
        },
        PluginVariable::Select { options, .. } => {
            if options.iter().any(|option| option.value == *raw) {
                raw.clone()
            } else {
                default_value(variable)
            }
        }
        PluginVariable::Color { .. } => match raw {
            PluginValue::String(v)
                if v.len() == 7
                    && v.starts_with('#')
                    && v[1..].bytes().all(|c| c.is_ascii_hexdigit()) =>
            {
                raw.clone()
            }
            _ => default_value(variable),
        },
        PluginVariable::Text { .. } | PluginVariable::Textarea { .. } => match raw {
            PluginValue::String(v) => PluginValue::String(v.clone()),
            _ => default_value(variable),
        },
    }
}

pub fn plugin_state(plugin: &PandaPlugin, state: &StoredState) -> StoredPluginState {
    let mut values: BTreeMap<String, PluginValue> = plugin
        .variables
        .iter()
        .map(|variable| (variable.key().to_string(), default_value(variable)))
        .collect();
    if let Some(saved) = state.get(&plugin.id) {
        for variable in &plugin.variables {
            if let Some(raw) = saved.values.get(variable.key()) {
                values.insert(variable.key().to_string(), coerce_value(variable, raw));
            }
        }
    }
    StoredPluginState {
        enabled: state
            .get(&plugin.id)
            .map(|saved| saved.enabled)
            .unwrap_or(plugin.enabled),
        values,
    }
}

fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

pub fn validate_plugin(plugin: &PandaPlugin) -> Result<(), String> {
    if !valid_id(&plugin.id) {
        return Err("El id del plugin no es válido.".into());
    }
    if plugin.name.trim().is_empty() {
        return Err(format!("El plugin \"{}\" necesita un título.", plugin.id));
    }
    let mut keys = std::collections::BTreeSet::new();
    for variable in &plugin.variables {
        if variable.key().trim().is_empty() {
            return Err(format!(
                "El plugin \"{}\" tiene una variable sin key.",
                plugin.id
            ));
        }
        if !keys.insert(variable.key().to_string()) {
            return Err(format!(
                "El plugin \"{}\" tiene la variable duplicada \"{}\".",
                plugin.id,
                variable.key()
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Default)]
pub struct PluginRegistry {
    dir: Option<std::path::PathBuf>,
    pub plugins: Vec<PandaPlugin>,
    pub state: StoredState,
    pub custom_scripts: Vec<PandaCustomScript>,
}

impl PluginRegistry {
    pub fn load() -> Self {
        Self::load_at(crate::ui::theme::config_dir())
    }

    pub(crate) fn load_at(dir: std::path::PathBuf) -> Self {
        Self {
            plugins: Vec::new(),
            state: load_state(&dir),
            custom_scripts: load_custom_scripts(&dir),
            dir: Some(dir),
        }
    }

    fn persist(&self, key: &str, data: &(impl serde::Serialize + ?Sized)) -> Result<(), String> {
        if let Some(dir) = &self.dir {
            write_json(dir.join(key), data).map_err(|e| format!("No se pudo guardar: {e}"))?;
        }
        Ok(())
    }

    pub fn register(&mut self, plugin: PandaPlugin) -> bool {
        if validate_plugin(&plugin).is_err() || self.find(&plugin.id).is_some() {
            return false;
        }
        self.plugins.push(plugin);
        true
    }

    pub fn unregister(&mut self, id: &str) -> bool {
        let Some(index) = self.plugins.iter().position(|p| p.id == id) else {
            return false;
        };
        self.plugins.remove(index);
        true
    }

    pub fn find(&self, id: &str) -> Option<&PandaPlugin> {
        self.plugins.iter().find(|plugin| plugin.id == id)
    }

    fn store_setting(&mut self, id: &str, entry: StoredPluginState) -> Result<(), String> {
        let mut next = self.state.clone();
        next.insert(id.to_owned(), entry);
        self.persist(STORAGE_KEY, &next)?;
        self.state = next;
        Ok(())
    }
    pub fn try_set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let p = self.find(id).ok_or("Plugin no encontrado.")?;
        let mut current = plugin_state(p, &self.state);
        if current.enabled != enabled {
            current.enabled = enabled;
            self.store_setting(id, current)?;
        }
        Ok(())
    }
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        self.try_set_enabled(id, enabled).is_ok()
    }
    pub fn try_set_value(&mut self, id: &str, key: &str, value: PluginValue) -> Result<(), String> {
        let p = self.find(id).ok_or("Plugin no encontrado.")?;
        let var = p
            .variables
            .iter()
            .find(|v| v.key() == key)
            .ok_or("Variable no encontrada.")?;
        let mut current = plugin_state(p, &self.state);
        current
            .values
            .insert(key.to_owned(), coerce_value(var, &value));
        self.store_setting(id, current)
    }
    pub fn set_value(&mut self, id: &str, key: &str, value: PluginValue) -> bool {
        self.try_set_value(id, key, value).is_ok()
    }

    pub fn get_value(&self, id: &str, key: &str) -> Option<PluginValue> {
        let plugin = self.find(id)?;
        plugin_state(plugin, &self.state).values.get(key).cloned()
    }

    pub fn store_script(&mut self, script: PandaCustomScript) -> Result<(), String> {
        let mut next = self.custom_scripts.clone();
        if let Some(old) = next.iter_mut().find(|s| s.id == script.id) {
            *old = script;
        } else {
            next.push(script);
        }
        self.persist(CUSTOM_SCRIPTS_KEY, &next)?;
        self.custom_scripts = next;
        Ok(())
    }

    pub fn remove_custom_script(&mut self, id: &str) -> Result<(), String> {
        let mut next = self.custom_scripts.clone();
        next.retain(|s| s.id != id);
        self.persist(CUSTOM_SCRIPTS_KEY, &next)?;
        self.custom_scripts = next;
        self.unregister(id);
        if self.state.remove(id).is_some() {
            let _ = self.persist(STORAGE_KEY, &self.state);
        }
        Ok(())
    }
}

