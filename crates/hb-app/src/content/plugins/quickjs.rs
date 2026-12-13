use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
pub const STACK_LIMIT: usize = 1024 * 1024;
pub const HOOK_TIMEOUT_MS: u64 = 5000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostCall {
    pub op: String,
    pub args: Vec<Value>,
}

impl HostCall {
    pub fn parse(op: &str, args_json: &str) -> Result<Self, String> {
        let args: Vec<Value> =
            serde_json::from_str(args_json).map_err(|e| format!("Argumentos inválidos: {e}"))?;
        Ok(Self {
            op: op.to_string(),
            args,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostReply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl HostReply {
    pub fn ok(value: Option<Value>) -> Self {
        Self {
            ok: true,
            has: Some(value.is_some()),
            value,
            error: None,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            has: None,
            value: None,
            error: Some(message.into()),
        }
    }

    pub fn into_result(self) -> Result<Option<Value>, String> {
        if self.ok {
            Ok(self.value)
        } else {
            Err(self
                .error
                .unwrap_or_else(|| "Error en el host del script.".into()))
        }
    }
}

pub trait SandboxHost {
    fn plugin_id(&self) -> &str;
    fn get(&self, key: &str) -> Option<Value>;
    fn set(&mut self, key: String, value: Value);
    fn values(&self) -> Value;
    fn log(&self, args: &[Value]);
    fn room_get(&self, key: &str) -> Option<Value>;
    fn room_call(&self, method: &str, args: &[Value]) -> Result<Option<Value>, String>;
    fn storage_get(&self, key: &str) -> Option<String>;
    fn storage_set(&mut self, key: String, value: String);
    fn storage_remove(&mut self, key: String);
    fn storage_clear(&mut self);
    fn storage_key(&self, index: usize) -> Option<String>;
    fn storage_len(&self) -> usize;
    fn plugins_list(&self) -> Value;
    fn plugins_is_enabled(&self, id: &str) -> bool;
    fn plugins_set_enabled(&mut self, id: &str, enabled: bool) -> bool;
    fn plugins_get_value(&self, id: &str, key: &str) -> Option<Value>;
    fn plugins_set_value(&mut self, id: &str, key: &str, value: Value) -> bool;
    fn plugins_get_values(&self, id: &str) -> Value;
    fn plugins_open(&mut self);
    fn plugins_close(&mut self);
    fn plugins_scripts_list(&self) -> Value;
}

fn string_arg(args: &[Value], index: usize) -> String {
    args.get(index)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub fn dispatch_host(host: &mut dyn SandboxHost, call: &HostCall) -> HostReply {
    let result: Result<Option<Value>, String> = match call.op.as_str() {
        "ctx.pluginId" => Ok(Some(Value::String(host.plugin_id().into()))),
        "ctx.values" => Ok(Some(host.values())),
        "ctx.get" => Ok(host.get(&string_arg(&call.args, 0))),
        "ctx.set" => {
            host.set(
                string_arg(&call.args, 0),
                call.args.get(1).cloned().unwrap_or(Value::Null),
            );
            Ok(None)
        }
        "ctx.log" => {
            host.log(&call.args);
            Ok(None)
        }
        "storage.getItem" => Ok(host
            .storage_get(&string_arg(&call.args, 0))
            .map(Value::String)),
        "storage.setItem" => {
            host.storage_set(string_arg(&call.args, 0), string_arg(&call.args, 1));
            Ok(None)
        }
        "storage.removeItem" => {
            host.storage_remove(string_arg(&call.args, 0));
            Ok(None)
        }
        "storage.clear" => {
            host.storage_clear();
            Ok(None)
        }
        "storage.key" => {
            let index = call.args.get(0).and_then(Value::as_f64).unwrap_or(0.0) as usize;
            Ok(host.storage_key(index).map(Value::String))
        }
        "storage.length" => Ok(Some(Value::from(host.storage_len()))),
        "room.get" => Ok(host.room_get(&string_arg(&call.args, 0))),
        "room.call" => {
            let method = string_arg(&call.args, 0);
            let params = call.args.get(1).cloned().unwrap_or(Value::Null);
            let params = params.as_array().cloned().unwrap_or_default();
            host.room_call(&method, &params)
        }
        "plugins.list" => Ok(Some(host.plugins_list())),
        "plugins.isEnabled" => Ok(Some(Value::Bool(
            host.plugins_is_enabled(&string_arg(&call.args, 0)),
        ))),
        "plugins.setEnabled" => Ok(Some(Value::Bool(host.plugins_set_enabled(
            &string_arg(&call.args, 0),
            call.args.get(1).and_then(Value::as_bool).unwrap_or(false),
        )))),
        "plugins.getValue" => {
            Ok(host.plugins_get_value(&string_arg(&call.args, 0), &string_arg(&call.args, 1)))
        }
        "plugins.setValue" => Ok(Some(Value::Bool(host.plugins_set_value(
            &string_arg(&call.args, 0),
            &string_arg(&call.args, 1),
            call.args.get(2).cloned().unwrap_or(Value::Null),
        )))),
        "plugins.getValues" => Ok(Some(host.plugins_get_values(&string_arg(&call.args, 0)))),
        "plugins.open" => {
            host.plugins_open();
            Ok(None)
        }
        "plugins.close" => {
            host.plugins_close();
            Ok(None)
        }
        "plugins.scriptsList" => Ok(Some(host.plugins_scripts_list())),
        other => Err(format!("Operación desconocida: \"{other}\".")),
    };
    match result {
        Ok(value) => HostReply::ok(value),
        Err(error) => HostReply::error(error),
    }
}

pub fn format_error(value: &Value) -> String {
    if let Some(object) = value.as_object() {
        let name = object.get("name").and_then(Value::as_str);
        let message = object.get("message").and_then(Value::as_str);
        if let (Some(name), Some(message)) = (name, message) {
            return format!("{name}: {message}");
        }
        if let Some(message) = message {
            return message.to_string();
        }
    }
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

