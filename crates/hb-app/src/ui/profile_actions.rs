use super::{profile_uid, AccentTarget, Shell};
use crate::content::{image_data, local_storage as storage};
use serde_json::{json, Value};
impl Shell {
    pub(crate) fn publish_profile_field(&mut self, field: Option<(&str, Value)>) {
        let uid = profile_uid();
        if uid.is_empty()
            || self.nickname.trim().is_empty()
            || self.profiles.deleting()
            || storage::get("pandaShare").as_deref() == Some("0")
        {
            return;
        }
        let mut p = json!({"name":self.nickname,"uid":uid,"ctry":self.country,"stats":self.stats,"col":if self.profile_color.t=="normal" {Value::Null}else{json!(self.profile_color)}});
        p["tag"] = if self.name_tag.t == "none" {
            Value::Null
        } else {
            json!(self.name_tag)
        };
        if let Some((name, value)) = field {
            p[name] = value;
        }
        storage::remove("pandaProfileDeleted");
        self.profiles.publish(p);
    }
    pub(super) fn commit_color(&mut self, target: AccentTarget) {
        storage::set(target.key(), json!(target.color(self)).to_string());
        self.publish_profile_field(None);
    }
    pub(super) fn edit_profile_image(&mut self, banner: bool, clear: bool) {
        let uri = if clear {
            None
        } else {
            let Some(path) = crate::platform::pick_image() else {
                return;
            };
            let limit = if banner { 3_000_000 } else { 2_000_000 };
            let Some(uri) = std::fs::metadata(&path)
                .ok()
                .filter(|m| m.len() <= limit as u64)
                .and_then(|_| image_data::read_data_uri(&path))
                .filter(|data| data.len() <= limit)
            else {
                self.toast("La imagen no se pudo leer o supera el tamaño permitido.");
                return;
            };
            Some(uri)
        };
        self.set_profile_image(banner, uri);
    }
    pub(super) fn set_profile_image(&mut self, banner: bool, uri: Option<String>) {
        let (key, field) = if banner {
            ("pandaBanner", "banner")
        } else {
            ("pandaProfileImg", "img")
        };
        if let Some(s) = &uri {
            storage::set(key, s);
        } else {
            storage::remove(key);
        }
        self.publish_profile_field(Some((field, json!(uri))));
    }
}

