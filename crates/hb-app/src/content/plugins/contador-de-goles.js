return {
  variables: [
    {type: 'text', key: 'aviso', label: 'Mensaje', default: '¡Gol!'},
    {type: 'number', key: 'goles', label: 'Goles del partido', default: 0}
  ],
  onGameStart(byPlayer, ctx) {
    ctx.set('goles', 0);
  },
  onTeamGoal(team, ctx) {
    const total = ctx.get('goles') + 1;
    ctx.set('goles', total);
   
    const team = team === 1 ? 'Rojo' : 'Azul';
    ctx.room.sendAnnouncement(`${ctx.values.aviso} ${equipo} (${total})`);
  }
};
