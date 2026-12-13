use crate::error::ProtoError;
use crate::reader::Reader;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoomInfo {
    pub id: String,
    pub version: u16,
    pub name: String,
    pub country: String,
    pub latitude: f32,
    pub longitude: f32,
    pub password_protected: bool,
    pub max_players: u8,
    pub players: u8,
}

impl RoomInfo {

    pub fn distance_km(&self, latitude: f64, longitude: f64) -> f64 {

        let lat1 = f64::from(self.latitude).to_radians();
        let lat2 = latitude.to_radians();
        let delta = f64::from(self.longitude).to_radians() - longitude.to_radians();
        let km = 6378. * (lat1.sin() * lat2.sin() + lat1.cos() * lat2.cos() * delta.cos()).acos();
        if km.is_finite() {
            km
        } else {
            22000.
        }
    }

    pub fn is_full(&self) -> bool {
        self.players >= self.max_players
    }
}

pub fn parse_room_list(data: &[u8]) -> Result<Vec<RoomInfo>, ProtoError> {
    let mut reader = Reader::new(data, false);
    let _version = reader.u8()?;
    let mut rooms = Vec::new();
    while reader.remaining() >= 4 {
        let id_len = reader.u16()? as usize;
        let id = crate::text::decode(reader.bytes(id_len)?)?;
        let data_len = reader.u16()? as usize;
        let room_data = reader.bytes(data_len)?;

        if let Ok(room) = parse_record(id, room_data) {
            rooms.push(room);
        }
    }
    if reader.remaining() != 0 {
        return Err(ProtoError::InvalidPayload(format!(
            "{} trailing bytes in room list",
            reader.remaining()
        )));
    }
    Ok(rooms)
}

fn parse_record(id: String, data: &[u8]) -> Result<RoomInfo, ProtoError> {
    let mut r = Reader::new(data, true);
    let version = r.u16()?;
    let name = r.short_string()?;
    let country = r.short_string()?;
    let latitude = r.f32()?;
    let longitude = r.f32()?;
    let password_protected = r.bool()?;
    let max_players = r.u8()?;
    let players = r.u8()?;
    let limit = crate::host::MAX_ROOM_PLAYERS;
    if usize::from(max_players.max(players)) > limit {
        return Err(ProtoError::InvalidPayload(format!(
            "room list player count exceeds {limit}"
        )));
    }
    Ok(RoomInfo {
        id,
        version,
        name: crate::text::display_prefix(&name, 40).into_owned(),
        country: crate::text::display_prefix(&country, 3).into_owned(),
        latitude,
        longitude,
        password_protected,
        max_players,
        players,
    })
}

