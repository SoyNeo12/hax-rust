(function () {
  "use strict";
  var host = globalThis.__pandaHost;
  var parse = JSON.parse;
  var stringify = JSON.stringify;
  var slice = Array.prototype.slice;
  function call(op, args) {
    var raw = host(op, stringify(args));
    var res = parse(raw);
    if (!res || res.ok !== true) {
      throw new Error(res && res.error ? res.error : "Error en el host del script.");
    }
    return res.has ? res.value : undefined;
  }
  var room = new Proxy({}, {
    get: function (_target, prop) {
      if (typeof prop !== "string") return undefined;
      if (prop === "available" || prop === "InputFlags" || prop === "CollisionFlags") {
        return call("room.get", [prop]);
      }
      return function () {
        return call("room.call", [prop, slice.call(arguments)]);
      };
    }
  });
  var storage = {
    getItem: function (key) { return call("storage.getItem", [String(key)]); },
    setItem: function (key, value) { call("storage.setItem", [String(key), String(value)]); },
    removeItem: function (key) { call("storage.removeItem", [String(key)]); },
    clear: function () { call("storage.clear", []); },
    key: function (index) { return call("storage.key", [Number(index)]); },
    get length() { return call("storage.length", []); }
  };
  var ctx = {
    get pluginId() { return call("ctx.pluginId", []); },
    get values() { return call("ctx.values", []); },
    get: function (key) { return call("ctx.get", [String(key)]); },
    set: function (key, value) { call("ctx.set", [String(key), value]); },
    get room() { return room; },
    get storage() { return storage; },
    log: function () { call("ctx.log", slice.call(arguments)); }
  };
  var PandaPlugins = {
    list: function () { return call("plugins.list", []); },
    isEnabled: function (id) { return call("plugins.isEnabled", [String(id)]); },
    setEnabled: function (id, enabled) { return call("plugins.setEnabled", [String(id), !!enabled]); },
    getValue: function (id, key) { return call("plugins.getValue", [String(id), String(key)]); },
    setValue: function (id, key, value) { return call("plugins.setValue", [String(id), String(key), value]); },
    getValues: function (id) { return call("plugins.getValues", [String(id)]); },
    open: function () { call("plugins.open", []); },
    close: function () { call("plugins.close", []); },
    get room() { return room; },
    scripts: {
      list: function () { return call("plugins.scriptsList", []); }
    }
  };
  var console = {
    log: function () { call("ctx.log", slice.call(arguments)); },
    info: function () { call("ctx.log", slice.call(arguments)); },
    warn: function () { call("ctx.log", slice.call(arguments)); },
    error: function () { call("ctx.log", slice.call(arguments)); }
  };
  globalThis.ctx = ctx;
  globalThis.room = room;
  globalThis.PandaPlugins = PandaPlugins;
  globalThis.console = console;
  globalThis.__pandaMeta = function () {
    var script = globalThis.__pandaScript;
    var out = {};
    if (script && typeof script === "object") {
      if (typeof script.name === "string") out.name = script.name;
      if (typeof script.enabled === "boolean") out.enabled = script.enabled;
      if (Array.isArray(script.variables)) out.variables = script.variables;
      out.hooks = Object.keys(script).filter(function (key) {
        return typeof script[key] === "function";
      });
    }
    return stringify(out);
  };
  globalThis.__pandaCallHook = function (name, argsJson) {
    try {
      var script = globalThis.__pandaScript;
      var fn = script && script[name];
      if (typeof fn !== "function") return stringify({ ok: true, has: false });
      var args = parse(argsJson);
      var result = fn.apply(script, args.concat([ctx]));
      if (result === undefined) return stringify({ ok: true, has: false });
      return stringify({ ok: true, has: true, value: result });
    } catch (error) {
      return stringify({ ok: false, error: String(error && error.message ? error.message : error) });
    }
  };
})();
