(function () {
  "use strict";
  var wake = globalThis.__pandaWakeTimer;
  delete globalThis.__pandaWakeTimer;
  var timers = {};
  var nextTimer = 0;
  globalThis.window = {
    setTimeout: function (fn, ms) {
      if (typeof fn !== "function") return 0;
      nextTimer += 1;
      timers[nextTimer] = { fn: fn, at: Date.now() + (Number(ms) || 0) };
      wake(timers[nextTimer].at);
      return nextTimer;
    },
    clearTimeout: function (id) {
      delete timers[id];
    }
  };
  globalThis.__pandaTick = function (now) {
    var next = Infinity;
    Object.keys(timers).forEach(function (id) {
      var timer = timers[id];
      if (!timer) return;
      if (now < timer.at) { next = Math.min(next, timer.at); return; }
      delete timers[id];
      try { timer.fn(); } catch (error) { }
    });
    return next;
  };
})();
