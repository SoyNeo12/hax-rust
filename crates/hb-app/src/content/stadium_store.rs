use std::collections::BTreeMap;
use std::path::PathBuf;

use hb_core::Stadium;
use serde::{Deserialize, Serialize};

use super::local_storage;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Meta {
    pub id: u64,
    pub name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Database {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    files: BTreeMap<String, String>,
    #[serde(default)]
    meta: Vec<Meta>,
}

fn path_in(dir: &std::path::Path) -> PathBuf {
    dir.join("stadiums.json")
}

fn read_in(dir: &std::path::Path) -> Result<Database, String> {
    match std::fs::File::open(path_in(dir)) {
        Ok(f) => serde_json::from_reader(std::io::BufReader::new(f)).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Database::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_in(dir: &std::path::Path, database: &Database) -> Result<(), String> {
    use std::io::Write;
    let target = path_in(dir);
    let temporary = target.with_extension("json.tmp");
    {
        let mut out =
            std::io::BufWriter::new(std::fs::File::create(&temporary).map_err(|e| e.to_string())?);
        serde_json::to_writer(&mut out, database).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
    }
    std::fs::rename(temporary, target).map_err(|e| e.to_string())
}

pub fn list() -> Vec<Meta> {
    list_in(&local_storage::config_dir())
}
fn list_in(dir: &std::path::Path) -> Vec<Meta> {
    #[derive(Deserialize)]
    struct Catalog {
        meta: Vec<Meta>,
    }
    std::fs::File::open(path_in(dir))
        .ok()
        .and_then(|f| serde_json::from_reader::<_, Catalog>(std::io::BufReader::new(f)).ok())
        .map(|c| c.meta)
        .unwrap_or_default()
}
pub fn load(id: u64) -> Result<Stadium, String> {
    load_in(&local_storage::config_dir(), id)
}
fn load_in(dir: &std::path::Path, id: u64) -> Result<Stadium, String> {
    Stadium::from_json5(&source_in(dir, id)?).map_err(|e| e.0)
}

pub fn export(id: u64) -> Result<String, String> {
    source_in(&local_storage::config_dir(), id)
}

fn source_in(dir: &std::path::Path, id: u64) -> Result<String, String> {

    use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, Visitor};
    struct Find<'a> {
        id: &'a str,
        outer: bool,
    }
    impl<'de> DeserializeSeed<'de> for Find<'_> {
        type Value = Option<String>;
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
            d.deserialize_map(self)
        }
    }
    impl<'de> Visitor<'de> for Find<'_> {
        type Value = Option<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("stadium file dictionary")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut m: M) -> Result<Self::Value, M::Error> {
            let mut value = None;
            while let Some(k) = m.next_key::<String>()? {
                if self.outer && k == "files" {
                    value = m.next_value_seed(Find {
                        id: self.id,
                        outer: false,
                    })?;
                } else if !self.outer && k == self.id {
                    value = Some(m.next_value()?);
                } else {
                    m.next_value::<IgnoredAny>()?;
                }
            }
            Ok(value)
        }
    }
    let f = std::fs::File::open(path_in(dir)).map_err(|e| e.to_string())?;
    let mut d = serde_json::Deserializer::from_reader(std::io::BufReader::new(f));
    Find {
        id: &id.to_string(),
        outer: true,
    }
    .deserialize(&mut d)
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Estadio no encontrado".into())
}
pub fn add(stadium: &Stadium) -> Result<Meta, String> {
    add_in(&local_storage::config_dir(), stadium)
}
fn add_in(dir: &std::path::Path, stadium: &Stadium) -> Result<Meta, String> {
    if !stadium.can_be_stored {
        return Err("El estadio no permite guardarse".into());
    }
    let name = if stadium.name.is_empty() {
        "Custom".to_string()
    } else {
        stadium.name.clone()
    };
    let serialized = stadium.to_json5();
    let mut database = read_in(dir)?;

    if let Some(row) = database
        .meta
        .iter()
        .find(|m| database.files.get(&m.id.to_string()) == Some(&serialized))
    {
        return Ok(row.clone());
    }
    let id = if database.next_id == 0 {
        database
            .meta
            .iter()
            .filter_map(|row| row.id.checked_add(1))
            .max()
            .unwrap_or(1)
    } else {
        database.next_id
    };
    database.next_id = id.checked_add(1).ok_or("No quedan IDs de estadio")?;
    database.files.insert(id.to_string(), serialized);
    database.meta.push(Meta {
        id,
        name: name.clone(),
    });
    write_in(dir, &database)?;
    Ok(Meta { id, name })
}

pub fn delete(id: u64) -> Result<(), String> {
    delete_in(&local_storage::config_dir(), id)
}

fn delete_in(dir: &std::path::Path, id: u64) -> Result<(), String> {
    let mut database = read_in(dir)?;
    database.files.remove(&id.to_string());
    database.meta.retain(|row| row.id != id);
    write_in(dir, &database)
}

