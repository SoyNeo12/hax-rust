"use strict";
var PandaBuiltins = (() => {
  var __defProp = Object.defineProperty;
  var __getOwnPropDesc = Object.getOwnPropertyDescriptor;
  var __getOwnPropNames = Object.getOwnPropertyNames;
  var __hasOwnProp = Object.prototype.hasOwnProperty;
  var __export = (target, all) => {
    for (var name in all)
      __defProp(target, name, { get: all[name], enumerable: true });
  };
  var __copyProps = (to, from, except, desc) => {
    if (from && typeof from === "object" || typeof from === "function") {
      for (let key of __getOwnPropNames(from))
        if (!__hasOwnProp.call(to, key) && key !== except)
          __defProp(to, key, { get: () => from[key], enumerable: !(desc = __getOwnPropDesc(from, key)) || desc.enumerable });
    }
    return to;
  };
  var __toCommonJS = (mod) => __copyProps(__defProp({}, "__esModule", { value: true }), mod);

  // src/content/plugins/builtin.ts
  var builtin_exports = {};
  __export(builtin_exports, {
    BUILTIN_PLUGINS: () => BUILTIN_PLUGINS
  });
  function hexColor(value, fallback = 16777215) {
    if (typeof value === "string" && /^#[0-9a-f]{6}$/i.test(value)) {
      return parseInt(value.slice(1), 16);
    }
    if (typeof value === "number" && Number.isFinite(value)) {
      return value | 0;
    }
    return fallback;
  }
  var joinMessage = {
    id: "join-message",
    name: "Mensaje de Bienvenida",
    enabled: false,
    variables: [
      {
        key: "message",
        label: "Mensaje",
        type: "text",
        default: "\xA1Bienvenido a la sala {n}!"
      },
      {
        key: "playerId",
        label: "Id del jugador (o nada si quieres que se mande a todos)",
        type: "number",
        default: null,
        min: 0
      },
      {
        key: "color",
        label: "Color del mensaje",
        type: "color",
        default: "#ffd54f"
      },
      {
        key: "style",
        label: "Estilo del texto",
        type: "select",
        default: "normal",
        options: [
          { label: "Normal", value: "normal" },
          { label: "Negrita", value: "bold" },
          { label: "Cursiva", value: "italic" },
          { label: "Peque\xF1o", value: "small" },
          { label: "Peque\xF1o + Negrita", value: "small-bold" },
          { label: "Peque\xF1o + Cursiva", value: "small-italic" }
        ]
      },
      {
        key: "sound",
        label: "Sonido del anuncio",
        type: "select",
        default: 0,
        options: [
          { label: "Silencioso", value: 0 },
          { label: "Normal", value: 1 },
          { label: "Menci\xF3n", value: 2 }
        ]
      }
    ],
    onEnable(ctx) {
      console.log("join-message cargado.");
    },
    onPlayerJoin(player, ctx) {
      const playerId = ctx.get("playerId");
      const targetId = playerId !== null ? ctx.room.getPlayer(playerId)?.id ?? null : null;
      const message = ctx.get("message").replace("{n}", player.name);
      const color = hexColor(ctx.get("color"));
      const style = ctx.get("style");
      const sound = ctx.get("sound");
      window.setTimeout(() => {
        try {
          if (!ctx.room.getPlayer(player.id)) return;
          ctx.room.sendAnnouncement(message, targetId, color, style, sound);
        } catch {
        }
      }, 1e3);
    }
  };
  function createGoalAnnouncer() {
    let lastPlayerTouch = [null, null];
    return {
      id: "goal-announcer",
      name: "Goleadores y asistencias",
      enabled: false,
      variables: [
        { key: "goal-message", label: "Mensaje de gol", type: "text", default: "\xA1GOOOOL de {n}!" },
        { key: "showAssist", label: "Anunciar asistencia", type: "boolean", default: false },
        { key: "showOwnGoals", label: "Anunciar autogoles", type: "boolean", default: false },
        { key: "showScore", label: "Anunciar marcador", type: "boolean", default: false },
        { key: "assist-message", label: "Mensaje de asistencia", type: "text", default: "\xA1Asistencia de {n}!" },
        { key: "owngoal-message", label: "Mensaje de autogol", type: "text", default: "\xA1Autogol de {n}!" },
        { key: "score-message", label: "Mensaje de marcador", type: "text", default: "Rojo {r}-{b} Azul" },
        { key: "color", label: "Color del anuncio", type: "color", default: "#ffd54f" },
        {
          key: "style",
          label: "Estilo del texto",
          type: "select",
          default: "normal",
          options: [
            { label: "Normal", value: "normal" },
            { label: "Negrita", value: "bold" },
            { label: "Cursiva", value: "italic" },
            { label: "Peque\xF1o", value: "small" },
            { label: "Peque\xF1o + Negrita", value: "small-bold" },
            { label: "Peque\xF1o + Cursiva", value: "small-italic" }
          ]
        }
      ],
      onEnable() {
        lastPlayerTouch = [null, null];
      },
      onDisable() {
        lastPlayerTouch = [null, null];
      },
      onGameStart() {
        lastPlayerTouch = [null, null];
      },
      onPlayerBallKick(player) {
        lastPlayerTouch[1] = lastPlayerTouch[0];
        lastPlayerTouch[0] = player.id;
      },
      onTeamGoal(team, ctx) {
        const [scorerTouch, assisterTouch] = lastPlayerTouch;
        lastPlayerTouch = [null, null];
        if (scorerTouch === null) return;
        const scorer = ctx.room.getPlayer(scorerTouch);
        if (!scorer) return;
        let text = "";
        if (scorer.team !== team) {
          if (ctx.get("showOwnGoals")) {
            text = ctx.get("owngoal-message").replace("{n}", scorer.name);
          }
        } else {
          text = ctx.get("goal-message").replace("{n}", scorer.name);
          if (assisterTouch !== null && ctx.get("showAssist")) {
            const assister = ctx.room.getPlayer(assisterTouch);
            if (assister && assister.id !== scorer.id && assister.team === scorer.team) {
              text += `
${ctx.get("assist-message").replace("{n}", assister.name)}`;
            }
          }
        }
        if (ctx.get("showScore")) {
          const scores = ctx.room.getScores();
          if (scores) {
            text += `
${ctx.get("score-message").replace("{r}", String(scores.red)).replace("{b}", String(scores.blue))}`;
          }
        }
        if (!text) return;
        ctx.room.sendAnnouncement(
          text,
          null,
          hexColor(ctx.get("color")),
          ctx.get("style"),
          2
        );
      }
    };
  }
  function createPowershot() {
    let powerActive = false;
    let heldBy = null;
    let armedBy = null;
    let activateTimer = null;
    let resetTimer = null;
    let disarmTimer = null;
    let ballColor = 16777215;
    const clearActivateTimer = () => {
      if (activateTimer !== null) {
        window.clearTimeout(activateTimer);
        activateTimer = null;
      }
    };
    const clearResetTimer = () => {
      if (resetTimer !== null) {
        window.clearTimeout(resetTimer);
        resetTimer = null;
      }
    };
    const clearDisarmTimer = () => {
      if (disarmTimer !== null) {
        window.clearTimeout(disarmTimer);
        disarmTimer = null;
      }
    };
    const resetPower = () => {
      powerActive = false;
      heldBy = null;
      armedBy = null;
      clearActivateTimer();
      clearDisarmTimer();
    };
    const rememberBallColor = (ctx) => {
      try {
        const ball = ctx.room.getDiscProperties(0);
        if (ball && typeof ball.color === "number") ballColor = ball.color;
      } catch {
      }
    };
    const restoreBall = (ctx) => {
      clearResetTimer();
      clearDisarmTimer();
      try {
        ctx.room.setDiscProperties(0, { ygravity: 0, color: ballColor });
      } catch {
      }
    };
    const restoreColor = (ctx) => {
      try {
        ctx.room.setDiscProperties(0, { color: ballColor });
      } catch {
      }
    };
    return {
      id: "powershot",
      name: "Powershot",
      enabled: false,
      variables: [
        { key: "comba-active", label: "Activar Comba", type: "boolean", default: false },
        { key: "comba-gravity", label: "Gravedad de la comba", type: "number", default: 0.05 },
        { key: "power-speed", label: "Potencia del power", type: "number", default: 1.8 },
        { key: "active-time", label: "Tiempo de activaci\xF3n (milisegundos)", type: "number", default: 1400 },
        { key: "power-color", label: "Color del power", type: "color", default: "#FF0000" },
        { key: "reset-time", label: "Tiempo de reinicio (milisegundos)", type: "number", default: 1200 }
      ],
      onEnable(ctx) {
        resetPower();
        clearResetTimer();
        rememberBallColor(ctx);
      },
      onDisable(ctx) {
        resetPower();
        restoreBall(ctx);
      },
      onGameStart(_, ctx) {
        resetPower();
        clearResetTimer();
        rememberBallColor(ctx);
      },
      onGameStop(_, ctx) {
        resetPower();
        restoreBall(ctx);
      },
      onPlayerBallControlStart(player, ctx) {
        if (heldBy === player.id) return;
        if (powerActive && armedBy === player.id) {
          clearDisarmTimer();
          heldBy = player.id;
          return;
        }
        if (heldBy !== null || powerActive) {
          const wasActive = powerActive;
          resetPower();
          if (wasActive) restoreColor(ctx);
        }
        heldBy = player.id;
        const color = hexColor(ctx.get("power-color"), 16711680);
        const activeTime = Number(ctx.get("active-time"));
        const delay = Number.isFinite(activeTime) && activeTime >= 0 ? activeTime : 1400;
        clearActivateTimer();
        activateTimer = window.setTimeout(() => {
          activateTimer = null;
          if (heldBy !== player.id) return;
          powerActive = true;
          armedBy = player.id;
          try {
            ctx.room.setDiscProperties(0, { color });
          } catch {
          }
        }, delay);
      },
      onPlayerBallControlEnd(player, ctx) {
        if (heldBy !== player.id) return;
        heldBy = null;
        clearActivateTimer();
        if (!powerActive || armedBy !== player.id) return;
        clearDisarmTimer();
        disarmTimer = window.setTimeout(() => {
          disarmTimer = null;
          if (!powerActive || armedBy !== player.id) return;
          resetPower();
          restoreColor(ctx);
        }, 300);
      },
      onPlayerBallKick(player, ctx) {
        if (!powerActive || armedBy !== player.id) return;
        const rawPowerSpeed = Number(ctx.get("power-speed"));
        const powerSpeed = Number.isFinite(rawPowerSpeed) && rawPowerSpeed > 0 ? rawPowerSpeed : 1.8;
        const rawGravity = Number(ctx.get("comba-gravity"));
        const combaGravity = Number.isFinite(rawGravity) ? rawGravity : 0.05;
        const rawResetTime = Number(ctx.get("reset-time"));
        const resetTime = Number.isFinite(rawResetTime) && rawResetTime >= 0 ? rawResetTime : 1200;
        const kick = player.kickVelocity;
        let xSpeed;
        let ySpeed;
        if (kick && Number.isFinite(kick.x) && Number.isFinite(kick.y)) {
          xSpeed = kick.x;
          ySpeed = kick.y;
        } else {
          const ball = ctx.room.getDiscProperties(0);
          if (!ball) return;
          xSpeed = Number(ball.xspeed);
          ySpeed = Number(ball.yspeed);
        }
        powerActive = false;
        heldBy = null;
        armedBy = null;
        clearActivateTimer();
        clearDisarmTimer();
        try {
          ctx.room.setDiscProperties(0, {
            xspeed: (Number.isFinite(xSpeed) ? xSpeed : 0) * powerSpeed,
            yspeed: (Number.isFinite(ySpeed) ? ySpeed : 0) * powerSpeed,
            ygravity: ctx.get("comba-active") ? combaGravity : 0,
            color: ballColor
          });
        } catch {
          restoreBall(ctx);
          return;
        }
        clearResetTimer();
        resetTimer = window.setTimeout(() => {
          resetTimer = null;
          try {
            ctx.room.setDiscProperties(0, { ygravity: 0, color: ballColor });
          } catch {
          }
        }, resetTime);
      }
    };
  }
  var scoreCommand = {
    id: "score-command",
    name: "Marcador (!score)",
    enabled: false,
    onPlayerChat(player, message, ctx) {
      if (message.trim().toLowerCase() !== "!score" || !ctx.room.available) return;
      const s = ctx.room.getScores();
      ctx.room.sendAnnouncement(s ? `Rojo ${s.red} \u2013 ${s.blue} Azul` : "No hay partido.", player.id, 16767858, "normal", 0);
      return false;
    }
  };
  var victoryNotice = {
    id: "victory-notice",
    name: "Resultado final",
    enabled: false,
    onTeamVictory(team, ctx) {
      if (ctx.room.available && (team === 1 || team === 2)) {
        ctx.room.sendAnnouncement(team === 1 ? "\xA1Victoria roja!" : "\xA1Victoria azul!", null, team === 1 ? 16746118 : 12040191, "bold", 0);
      }
    }
  };
  var BUILTIN_PLUGINS = [
    joinMessage,
    createGoalAnnouncer(),
    createPowershot(),
    scoreCommand,
    victoryNotice
  ];
  return __toCommonJS(builtin_exports);
})();
