use std::time::{Duration, Instant};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{Arc, Mutex},
};

use rquickjs::{CatchResultExt, Context, Function, Runtime, Value as JsValue};
use serde_json::{json, Value};

use super::js;
use super::quickjs::{dispatch_host, HostCall, SandboxHost, SandboxMeta, HOOK_TIMEOUT_MS};
use super::registry::PluginRegistry;
use crate::content::local_storage as storage;

const MAX_LOG_LINES: usize = 256;

pub struct NativeSandboxHost {
    plugin_id: String,
    registry: Arc<Mutex<PluginRegistry>>,
    room: Arc<Value>,
    logs: Arc<Mutex<Vec<String>>>,
    actions: Arc<Mutex<Vec<Value>>>,
}

impl NativeSandboxHost {
    pub fn new(
        plugin_id: impl Into<String>,
        registry: Arc<Mutex<PluginRegistry>>,
        room: impl Into<Arc<Value>>,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            registry,
            room: room.into(),
            logs: Arc::new(Mutex::new(Vec::new())),
            actions: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn set_room(&mut self, room: impl Into<Arc<Value>>) {
        self.room = room.into();
    }

    pub fn logs(&self) -> Arc<Mutex<Vec<String>>> {
        self.logs.clone()
    }

    pub fn actions(&self) -> Arc<Mutex<Vec<Value>>> {
        self.actions.clone()
    }

    fn can_manage(&self) -> bool {
        super::scripts::is_host(&self.room)
    }

    fn write_value(&self, id: &str, key: &str, value: Value) -> bool {
        if !self.can_manage() {
            return false;
        }
        let value = serde_json::from_value(value).unwrap_or(super::types::PluginValue::Null);
        self.registry
            .lock()
            .is_ok_and(|mut r| r.set_value(id, key, value))
    }

    fn queue(&self, method: &str, args: &[Value]) {
        let mut action = json!({ "method": method, "args": args });
        if let Some(object) = action.as_object_mut() {
            if let Some(id) = js::integer_id(args.first()).filter(|id| *id >= 0) {
                object.insert("id".to_string(), json!(id));
            }
        }
        if let Ok(mut actions) = self.actions.lock() {
            actions.push(action);
        }
    }
}

impl SandboxHost for NativeSandboxHost {
    fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    fn get(&self, key: &str) -> Option<Value> {
        self.registry
            .lock()
            .ok()
            .and_then(|registry| registry.get_value(&self.plugin_id, key))
            .and_then(|value| serde_json::to_value(value).ok())
    }

    fn set(&mut self, key: String, value: Value) {
        self.write_value(&self.plugin_id, &key, value);
    }

    fn values(&self) -> Value {
        self.plugins_get_values(&self.plugin_id)
    }

    fn log(&self, args: &[Value]) {
        let line = args
            .iter()
            .map(|value| match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            })
            .collect::<Vec<_>>()
            .join(" ");
        if let Ok(mut logs) = self.logs.lock() {
            if logs.len() >= MAX_LOG_LINES {
                let drop = logs.len() / 2;
                logs.drain(..drop);
            }
            logs.push(line);
        }
    }

    fn room_get(&self, key: &str) -> Option<Value> {
        if key == "available" {
            return Some(Value::Bool(self.can_manage()));
        }
        self.room.get(key).cloned()
    }

    fn room_call(&self, method: &str, args: &[Value]) -> Result<Option<Value>, String> {

        let available = self.can_manage();
        if matches!(method, "clearBans" | "setPassword") && !available {
            return Err(format!("{method} solo esta disponible en la sala hoster."));
        }
        if !available {
            return Err("No sos hoster.".to_string());
        }
        let player = |id: i32| {
            self.room
                .get("players")
                .and_then(Value::as_array)
                .and_then(|players| {
                    players
                        .iter()
                        .find(|player| player.get("id").and_then(Value::as_i64) == Some(id as i64))
                        .cloned()
                })
        };
        match method {
            "getPlayer" => Ok(js::integer_id(args.first()).and_then(player)),
            "getPlayerList" => Ok(Some(
                self.room
                    .get("players")
                    .cloned()
                    .unwrap_or_else(|| json!([])),
            )),
            "getScores" => Ok(self.room.get("scores").cloned()),
            "getBallPosition" => Ok(self.room.get("ball").cloned()),
            "getDiscProperties" => Ok(js::index(args.first()).and_then(|index| {
                self.room
                    .get("discs")
                    .and_then(Value::as_array)
                    .and_then(|discs| discs.get(index).cloned())
            })),
            "getPlayerDiscProperties" => {
                let Some(id) = js::integer_id(args.first()) else {
                    return Ok(None);
                };
                if player(id).is_none() {
                    return Ok(None);
                }
                Ok(self
                    .room
                    .get("playerDiscs")
                    .and_then(Value::as_object)
                    .and_then(|discs| discs.get(&id.to_string()))
                    .filter(|value| !value.is_null())
                    .cloned())
            }
            "sendChat"
            | "sendAnnouncement"
            | "setPlayerAdmin"
            | "setPlayerTeam"
            | "kickPlayer"
            | "setTeamsLock"
            | "setTeamColors"
            | "startGame"
            | "stopGame"
            | "pauseGame"
            | "setPlayerAvatar"
            | "setDiscProperties"
            | "setPlayerDiscProperties"
            | "setCustomStadium"
            | "setDefaultStadium" => {
                self.queue(method, args);
                Ok(None)
            }
            "clearBans" | "setPassword" => {
                self.queue(method, args);
                Ok(None)
            }
            _ => Err(format!("Metodo de sala desconocido: \"{method}\".")),
        }
    }

    fn storage_get(&self, key: &str) -> Option<String> {
        storage::get(key)
    }
    fn storage_set(&mut self, key: String, value: String) {
        if self.can_manage() {
            storage::set(&key, value);
        }
    }
    fn storage_remove(&mut self, key: String) {
        if self.can_manage() {
            storage::remove(&key);
        }
    }
    fn storage_clear(&mut self) {
        if !self.can_manage() {
            return;
        }
        for key in storage::keys_with_prefix("") {
            storage::remove(&key);
        }
    }
    fn storage_key(&self, index: usize) -> Option<String> {
        storage::keys_with_prefix("").get(index).cloned()
    }
    fn storage_len(&self) -> usize {
        storage::keys_with_prefix("").len()
    }

    fn plugins_list(&self) -> Value {
        self.registry
            .lock()
            .ok()
            .map(|registry| serde_json::to_value(&registry.plugins).unwrap_or_else(|_| json!([])))
            .unwrap_or_else(|| json!([]))
    }
    fn plugins_is_enabled(&self, id: &str) -> bool {
        self.can_manage()
            && self
                .registry
                .lock()
                .ok()
                .and_then(|registry| {
                    registry.find(id).map(|plugin| {
                        super::registry::plugin_state(plugin, &registry.state).enabled
                    })
                })
                .unwrap_or(false)
    }
    fn plugins_set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        self.can_manage()
            && self
                .registry
                .lock()
                .is_ok_and(|mut r| r.set_enabled(id, enabled))
    }
    fn plugins_get_value(&self, id: &str, key: &str) -> Option<Value> {
        self.registry
            .lock()
            .ok()
            .and_then(|registry| registry.get_value(id, key))
            .and_then(|value| serde_json::to_value(value).ok())
    }
    fn plugins_set_value(&mut self, id: &str, key: &str, value: Value) -> bool {
        self.write_value(id, key, value)
    }
    fn plugins_get_values(&self, id: &str) -> Value {
        self.registry
            .lock()
            .ok()
            .and_then(|registry| {
                registry.find(id).and_then(|plugin| {
                    serde_json::to_value(
                        super::registry::plugin_state(plugin, &registry.state).values,
                    )
                    .ok()
                })
            })
            .unwrap_or_else(|| json!({}))
    }
    fn plugins_open(&mut self) {}
    fn plugins_close(&mut self) {}
    fn plugins_scripts_list(&self) -> Value {
        self.registry
            .lock()
            .ok()
            .map(|registry| serde_json::to_value(&registry.custom_scripts).unwrap_or_else(|_| json!([])))
            .unwrap_or_else(|| json!([]))
    }
}

pub struct NativeSandbox {
    runtime: Runtime,
    ctx: Context,
    deadline: Arc<Mutex<Instant>>,
    host: Arc<Mutex<NativeSandboxHost>>,
    next_timer: Rc<Cell<f64>>,
    pub meta: SandboxMeta,
    pub hooks: Vec<String>,
}

impl NativeSandbox {

    pub fn new(code: &str, host: NativeSandboxHost) -> Result<Self, String> {
        Self::new_with_prelude(code, "", host)
    }

    pub fn new_with_prelude(
        code: &str,
        prelude: &str,
        host: NativeSandboxHost,
    ) -> Result<Self, String> {
        let runtime = Runtime::new().map_err(|error| error.to_string())?;
        runtime.set_memory_limit(super::quickjs::MEMORY_LIMIT);
        runtime.set_max_stack_size(super::quickjs::STACK_LIMIT);
        let deadline = Arc::new(Mutex::new(Instant::now() + Duration::from_millis(HOOK_TIMEOUT_MS)));
        let interrupt_deadline = deadline.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            interrupt_deadline
                .lock()
                .map(|deadline| Instant::now() > *deadline)
                .unwrap_or(false)
        })));
        let ctx = Context::full(&runtime).map_err(|error| error.to_string())?;
        let host = Arc::new(Mutex::new(host));

        let next_timer = Rc::new(Cell::new(f64::INFINITY));
        ctx.with(|ctx| {
            let bridge = host.clone();
            let host_fn = Function::new(ctx.clone(), move |op: String, args: String| {
                let call = match HostCall::parse(&op, &args) {
                    Ok(call) => call,
                    Err(error) => {
                        return serde_json::to_string(&super::quickjs::HostReply::error(error))
                            .unwrap_or_else(|_| "{\"ok\":false}".into())
                    }
                };
                let reply = bridge
                    .lock()
                    .map(|mut host| dispatch_host(&mut *host, &call))
                    .unwrap_or_else(|_| super::quickjs::HostReply::error("host bloqueado"));
                serde_json::to_string(&reply).unwrap_or_else(|_| "{\"ok\":false}".into())
            })
            .map_err(|error| error.to_string())?;
            ctx.globals()
                .set("__pandaHost", host_fn)
                .map_err(|error| error.to_string())?;

            reset_deadline(&deadline);
            let _: JsValue = ctx
                .eval(include_str!("panda-setup.js"))
                .map_err(|error| error.to_string())?;
            let wake = next_timer.clone();
            let notify = Function::new(ctx.clone(), move |at: f64| wake.set(wake.get().min(at)))
                .map_err(|e| e.to_string())?;
            ctx.globals()
                .set("__pandaWakeTimer", notify)
                .map_err(|e| e.to_string())?;
            let _: JsValue = ctx
                .eval(include_str!("panda-timers.js"))
                .map_err(|error| error.to_string())?;
            if !prelude.is_empty() {
                let _: JsValue = ctx.eval(prelude).map_err(|error| error.to_string())?;
            }

            reset_deadline(&deadline);
            let source = format!("(function () {{\n\"use strict\";\n{code}\n}})()");
            let script: JsValue = ctx
                .eval(source)
                .catch(&ctx)
                .map_err(|error| error.to_string())?;
            if !script.is_object() || script.is_array() || script.is_function() {
                return Err("El script debe devolver un objeto: return { … };".to_owned());
            }
            ctx.globals()
                .set("__pandaScript", script)
                .map_err(|error| error.to_string())?;

            reset_deadline(&deadline);
            let raw: String = ctx.eval("__pandaMeta()").map_err(|error| error.to_string())?;
            let meta: SandboxMeta = serde_json::from_str(&raw).unwrap_or_default();
            let hooks = meta.hooks.clone();
            Ok((meta, hooks))
        })
        .map(|(meta, hooks)| Self {
            runtime,
            next_timer,
            ctx,
            deadline,
            host,
            meta,
            hooks,
        })
    }

    pub fn call_hook(&self, name: &str, args: &[Value]) -> Result<Option<Value>, String> {
        reset_deadline(&self.deadline);
        self.ctx.with(|ctx| {
            let args_json = serde_json::to_string(args).map_err(|e| e.to_string())?;
            let hook: Function = ctx
                .globals()
                .get("__pandaCallHook")
                .map_err(|e: rquickjs::Error| e.to_string())?;
            let raw: String = hook.call((name, args_json)).map_err(|e| e.to_string())?;
            let envelope: Value = serde_json::from_str(&raw)
                .map_err(|_| "El script devolvió un resultado inválido.".to_string())?;
            if envelope.get("ok").and_then(Value::as_bool) != Some(true) {
                return Err(envelope
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Error en el hook del script.")
                    .to_string());
            }
            Ok(envelope
                .get("value")
                .filter(|value| !value.is_null())
                .cloned())
        })
    }

    pub fn tick(&self) {
        if self.next_timer.get() == f64::INFINITY {
            return;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0., |d| d.as_millis() as f64);
        self.tick_at(now);
    }
    fn tick_at(&self, now: f64) -> bool {
        if now < self.next_timer.get() {
            return false;
        }

        self.next_timer.set(f64::INFINITY);
        reset_deadline(&self.deadline);
        let next = self
            .ctx
            .with(|ctx| -> rquickjs::Result<f64> {
                let tick: Function = ctx.globals().get("__pandaTick")?;
                tick.call((now,))
            })
            .unwrap_or(now + 16.);
        self.next_timer.set(next.min(self.next_timer.get()));
        true
    }

    pub fn host(&self) -> Option<Arc<Mutex<NativeSandboxHost>>> {
        Some(self.host.clone())
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }
}

fn reset_deadline(deadline: &Arc<Mutex<Instant>>) {
    if let Ok(mut value) = deadline.lock() {
        *value = Instant::now() + Duration::from_millis(HOOK_TIMEOUT_MS);
    }
}

