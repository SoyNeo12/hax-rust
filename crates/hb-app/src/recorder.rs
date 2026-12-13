use hb_proto::{
    replay::{write_replay_event, write_replay_stream},
    GoalMarker, LiveEvent, RoomState, Writer,
};
use std::{
    fs::File,
    io::{self, BufWriter, Seek, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Recorder {
    first_frame: u32,
    last_frame: u32,
    room: RoomState,
    goals: Vec<GoalMarker>,
    packet: Writer,
    events: BufWriter<File>,
}

impl Recorder {
    pub fn new(room: RoomState, first_frame: u32) -> io::Result<Self> {
        Ok(Self {
            first_frame,
            last_frame: first_frame,
            room,
            goals: Vec::new(),
            packet: Writer::new(false),
            events: BufWriter::new(crate::replay_files::event_spool()?),
        })
    }

    pub fn event(&mut self, frame: u32, player_id: u16, event: &LiveEvent) -> io::Result<()> {
        if frame >= self.first_frame {
            self.packet.clear();
            write_replay_event(
                &mut self.packet,
                frame.saturating_sub(self.last_frame),
                player_id,
                event,
            )
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            self.events.write_all(self.packet.as_slice())?;
            self.last_frame = frame;
        }
        Ok(())
    }

    pub fn goal(&mut self, frame: u32, team_id: u8) -> io::Result<()> {
        if frame >= self.first_frame {
            if self.goals.len() == usize::from(u16::MAX) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "too many HBR2 goal markers",
                ));
            }
            self.goals.push(GoalMarker {
                frame_no: frame - self.first_frame,
                team_id,
            });
        }
        Ok(())
    }

    pub fn finish(self, end_frame: u32) -> FinishedRecording {
        let frames = end_frame.saturating_sub(self.first_frame);
        FinishedRecording {
            recorder: self,
            frames,
        }
    }
}

pub struct FinishedRecording {
    recorder: Recorder,
    frames: u32,
}

impl FinishedRecording {
    fn write_to(&mut self, out: impl Write) -> io::Result<()> {
        let r = &mut self.recorder;
        r.events.flush()?;
        let file = r.events.get_mut();
        file.rewind()?;
        write_replay_stream(out, 3, self.frames, &r.goals, &r.room, file)
    }

}

pub fn save_replay(replay: &mut FinishedRecording) -> Result<PathBuf, String> {
    let (path, mut file) = crate::replay_files::reserve(&replay_stem(), "hbr2")?;
    if let Err(e) = replay.write_to(&mut file) {
        drop(file);
        let _ = std::fs::remove_file(&path);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(path)
}

fn replay_stem() -> String {
    let (year, month, day, hour, minute) = utc_now();
    format!("HBReplay-{year:04}-{month:02}-{day:02}-{hour:02}h{minute:02}m")
}

fn utc_now() -> (i64, u32, u32, u32, u32) {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0);
    civil_from_timestamp(seconds)
}

fn civil_from_timestamp(seconds: i64) -> (i64, u32, u32, u32, u32) {
    let days = seconds.div_euclid(86_400);
    let daytime = seconds.rem_euclid(86_400);

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += (month <= 2) as i64;
    (
        year,
        month as u32,
        day as u32,
        (daytime / 3600) as u32,
        ((daytime % 3600) / 60) as u32,
    )
}

