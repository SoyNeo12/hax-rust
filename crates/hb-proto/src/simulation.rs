use crate::{DiscState, FrameRecord, GameState, LiveEvent, ReplayData, ReplayPlayer, RoomState};
use hb_core::{physics::MatchState, Disc, DiscKind, Game, Input, Player, Team};

pub fn game_from_room(room: &RoomState) -> Game {
    let mut game = Game::new(room.stadium.clone());
    game.teams_locked = room.teams_locked;
    game.score_limit = room.score_limit.max(0) as u32;
    game.time_limit_minutes = room.time_limit.max(0) as u32;
    game.kick_rate_max = room.kick_rate_max.max(0) as u32;
    game.kick_rate_rate = room.kick_rate_rate.into();
    game.kick_rate_min = room.kick_rate_min.into();
    game.set_team_kit(Team::Red, &room.red_team_colors);
    game.set_team_kit(Team::Blue, &room.blue_team_colors);

    if let Some(state) = &room.game_state {

        for (i, wire) in state.discs.iter().enumerate() {
            let disc = Disc {
                pos: wire.pos,
                speed: wire.speed,
                gravity: wire.gravity,
                radius: wire.radius,
                inv_mass: wire.inv_mass,
                damping: wire.damping,
                b_coef: wire.b_coef,
                c_group: wire.c_group,
                c_mask: wire.c_mask,
                color: wire.color,
                kind: if i == game.ball {
                    DiscKind::Ball
                } else {
                    DiscKind::Static
                },
                kicking: false,
            };
            if i < game.discs.len() {
                game.discs[i] = disc;
            } else {
                game.discs.push(disc);
            }
        }
        game.match_state = match state.state {
            0 => MatchState::Kickoff,
            1 => MatchState::Playing,
            2 => MatchState::GoalPause,
            _ => MatchState::Ended,
        };
        game.goal_pause_ticks = state.goal_tick_counter.max(0) as u32;
        game.restore_pause_ticks(state.pause_game_tick_counter.max(0) as u32);
        game.time = state.time_elapsed;
        game.score_red = state.red_score.max(0) as u32;
        game.score_blue = state.blue_score.max(0) as u32;
        game.kickoff_team = match state.goal_conceding_team {
            1 => Team::Red,
            2 => Team::Blue,
            _ => Team::Spectator,
        };
    } else {
        game.stop_match();
    }
    game.players.reserve(room.players.len());
    for p in &room.players {
        let disc = usize::try_from(p.disc_index)
            .ok()
            .filter(|&i| {
                room.game_state.is_some()
                    && p.team != Team::Spectator
                    && i > game.stadium.discs.len()
                    && i < game.discs.len()
            })
            .unwrap_or(usize::MAX);
        if let Some(d) = game.discs.get_mut(disc) {
            d.kind = DiscKind::Player(p.id);
            d.kicking = p.is_kicking;
        }
        game.players.push(Player {
            id: p.id,
            name: p.name.clone().unwrap_or_else(|| format!("Player {}", p.id)),
            team: p.team,
            disc,
            is_admin: p.is_admin,
            number: p.avatar_number,
            avatar: p.avatar.clone(),
            host_avatar: p.headless_avatar.clone(),
            typing: false,
            ping: 0,
            country: p.flag.clone(),
            desynced: p.sync,
            metadata: p.metadata,
            input: Input::from_bits(p.input as u32),
            kick_triggered: p.is_kicking,
            kick_cooldown: p.kick_rate_min_tick_counter.into(),
            kick_burst: p.kick_rate_max_tick_counter.into(),
        });
    }
    game
}

pub fn room_from_game(game: &Game, name: Option<String>) -> RoomState {
    RoomState {
        name,
        teams_locked: game.teams_locked,
        score_limit: game.score_limit as i32,
        time_limit: game.time_limit_minutes as i32,
        kick_rate_max: game.kick_rate_max as i16,
        kick_rate_rate: game.kick_rate_rate as u8,
        kick_rate_min: game.kick_rate_min as u8,
        stadium: (*game.stadium).clone(),
        red_team_colors: game.red_kit.clone(),
        blue_team_colors: game.blue_kit.clone(),
        game_state: game.is_running().then(|| game_state(game)),
        players: game
            .players
            .iter()
            .map(|p| ReplayPlayer {
                id: p.id,
                name: Some(p.name.clone()),
                is_admin: p.is_admin,
                avatar_number: p.number,
                avatar: p.avatar.clone(),
                headless_avatar: p.host_avatar.clone(),
                flag: p.country.clone(),
                metadata: p.metadata,
                sync: p.desynced,
                input: p.input.bits() as i32,
                is_kicking: p.kick_triggered,
                kick_rate_max_tick_counter: p.kick_burst as i16,
                kick_rate_min_tick_counter: p.kick_cooldown as u8,
                team: p.team,
                disc_index: i16::try_from(p.disc).unwrap_or(-1),
            })
            .collect(),
    }
}

fn game_state(game: &Game) -> GameState {
    GameState {
        discs: game.discs.iter().map(disc_state).collect(),
        goal_tick_counter: game.goal_pause_ticks as i32,
        state: match game.match_state {
            hb_core::physics::MatchState::Kickoff => 0,
            hb_core::physics::MatchState::Playing => 1,
            hb_core::physics::MatchState::GoalPause => 2,
            hb_core::physics::MatchState::Ended => 3,
        },
        red_score: game.score_red as i32,
        blue_score: game.score_blue as i32,
        time_elapsed: game.time,
        pause_game_tick_counter: game.pause_ticks() as i32,
        goal_conceding_team: match game.kickoff_team {
            Team::Red => 1,
            Team::Blue => 2,
            Team::Spectator => 0,
        },
    }
}

fn disc_state(disc: &hb_core::Disc) -> DiscState {
    DiscState {
        pos: disc.pos,
        speed: disc.speed,
        gravity: disc.gravity,
        radius: disc.radius,
        b_coef: disc.b_coef,
        inv_mass: disc.inv_mass,
        damping: disc.damping,
        color: disc.color,
        c_mask: disc.c_mask,
        c_group: disc.c_group,
    }
}

pub fn allows_event(game: &Game, actor: u32, event: &LiveEvent) -> bool {
    use LiveEvent::*;
    let admin = || actor == 0 || game.player(actor).is_some_and(|p| p.is_admin);
    match event {
        PlayerJoin { id, .. } => actor == 0 && *id >= 0,
        Chat { .. }
        | Raw { .. }
        | PlayerOrder { .. }
        | PingList { .. }
        | PlayerAvatarUrl { .. } => actor == 0,
        DiscProperties { .. } => actor == 0 && game.is_running(),
        GameStart | StadiumChange { .. } | Limit { .. } => admin() && !game.is_running(),
        GameStop | Pause { .. } => admin() && game.is_running(),
        PlayerAdminChange { id, .. } | PlayerLeave { id, .. } => admin() && *id > 0,
        PlayerTeamChange { id, .. } => {
            admin() || (u32::try_from(*id) == Ok(actor) && !game.teams_locked && !game.is_running())
        }
        AutoTeam | KickRate { .. } | TeamsLock { .. } | TeamColors { .. } => admin(),
        Avatar { .. }
        | PlayerInput { .. }
        | PlayerChat { .. }
        | PlayerAvatar { .. }
        | PlayerCountry { .. } => game.player(actor).is_some(),
    }
}

pub fn apply_frame(game: &mut Game, record: &FrameRecord) {
    apply_event(game, record.id as u32, &record.event);
}

pub fn apply_event(game: &mut Game, actor: u32, event: &LiveEvent) {
    if !allows_event(game, actor, event) {
        return;
    }
    match event {
        LiveEvent::PlayerInput { input } => {
            game.set_input(actor, Input::from_bits(*input));
        }
        LiveEvent::PlayerJoin {
            id,
            name,
            flag,
            country,
        } => {
            let id = (*id).max(0) as u32;
            let name = name.clone().unwrap_or_else(|| format!("Player {id}"));
            if game.add_player_with_id(id, name, Team::Spectator) {
                let p = game.player_mut(id).unwrap();
                p.avatar.clone_from(flag);
                p.country.clone_from(country);
                p.is_admin = false;
            }
        }
        LiveEvent::PlayerLeave { id, .. } => {
            if *id >= 0 {
                game.remove_player(*id as u32);
            }
        }
        LiveEvent::GameStart => {
            if !game.is_running() {
                game.start_match();
            }
        }
        LiveEvent::GameStop => game.stop_match(),
        LiveEvent::Pause { paused } => game.set_paused(*paused),
        LiveEvent::Limit { kind, value } => {
            let value = (*value).clamp(0, 99) as u32;
            match kind {
                0 => game.score_limit = value,
                1 => game.time_limit_minutes = value,
                _ => {}
            }
        }
        LiveEvent::StadiumChange { stadium } => {
            game.set_stadium(stadium.clone());
        }
        LiveEvent::PlayerTeamChange { id, team } => {
            if *id >= 0 {
                game.set_player_team(*id as u32, *team);
            }
        }
        LiveEvent::TeamsLock { locked } => {
            game.teams_locked = *locked;
        }
        LiveEvent::PlayerAdminChange { id, admin } => {
            if *id >= 0 {
                if let Some(player) = game.player_mut(*id as u32) {
                    player.is_admin = *admin;
                }
            }
        }
        LiveEvent::AutoTeam => auto_team(game),
        LiveEvent::TeamColors { team, colors } => game.set_team_kit(*team, colors),
        LiveEvent::PlayerOrder { append, ids } => game.reorder_players(*append, ids),
        LiveEvent::KickRate { min, rate, max } => game.set_kick_rate(*min, *rate, *max),
        LiveEvent::DiscProperties {
            disc,
            player,
            floats,
            ints,
        } => {
            let index = if *player {
                if *disc < 0 {
                    return;
                }
                match game.player(*disc as u32) {
                    Some(player) => player.disc,
                    None => return,
                }
            } else {
                if *disc < 0 {
                    return;
                }
                *disc as usize
            };
            if index != usize::MAX {
                game.apply_disc_properties(index, floats, ints);
            }
        }

        LiveEvent::Avatar { value } => {
            if let Some(p) = game.player_mut(actor) {
                match value {
                    0 => p.typing = true,
                    1 => p.typing = false,
                    _ => {}
                }
            }
        }

        LiveEvent::PlayerAvatar { enabled } => {
            if let Some(p) = game.player_mut(actor) {
                p.desynced = *enabled;
            }
        }
        LiveEvent::PlayerCountry { country } => {
            if let Some(p) = game.player_mut(actor) {
                p.avatar.clone_from(country);
            }
        }
        LiveEvent::PlayerAvatarUrl { avatar, id } if actor == 0 && *id >= 0 => {
            if let Some(p) = game.player_mut(*id as u32) {
                p.host_avatar.clone_from(avatar);
            }
        }
        LiveEvent::Chat { .. }
        | LiveEvent::Raw { .. }
        | LiveEvent::PlayerChat { .. }
        | LiveEvent::PlayerAvatarUrl { .. } => {}
        LiveEvent::PingList { values } => {
            for (p, value) in game.players.iter_mut().zip(values) {
                p.ping = *value;
            }
        }
    }
}

fn auto_team(game: &mut Game) {
    let mut spectators = Vec::new();
    let mut red = 0usize;
    let mut blue = 0usize;
    for player in &game.players {
        match player.team {
            Team::Spectator => spectators.push(player.id),
            Team::Red => red += 1,
            Team::Blue => blue += 1,
        }
    }
    if spectators.is_empty() {
        return;
    }
    if red == blue {
        if spectators.len() < 2 {
            return;
        }
        game.set_player_team(spectators[0], Team::Red);
        game.set_player_team(spectators[1], Team::Blue);
    } else {
        let team = if blue > red { Team::Red } else { Team::Blue };
        game.set_player_team(spectators[0], team);
    }
}

pub fn step_replay(game: &mut Game, replay: &ReplayData, frame: u32, cursor: &mut usize) {
    step_replay_with(game, replay, frame, cursor, |_, _| {});
}

pub fn replay_view<'a>(game: &Game, scratch: &'a mut Option<Game>, fraction: f64) -> &'a Game {
    let view = game.copy_for_view(scratch);
    view.step(fraction);
    view
}

pub fn step_replay_with(
    game: &mut Game,
    replay: &ReplayData,
    frame: u32,
    cursor: &mut usize,
    mut observe: impl FnMut(&Game, &crate::ReplayEvent),
) {
    if frame >= replay.total_frames {
        return;
    }
    while let Some(record) = replay.events.get(*cursor) {
        if record.frame > frame {
            break;
        }
        observe(game, record);
        apply_event(game, record.player_id as u32, &record.event);
        *cursor += 1;
    }
    game.tick();
}
