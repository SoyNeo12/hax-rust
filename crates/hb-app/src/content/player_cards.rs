#![allow(non_snake_case)]

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardStats {
    pub g: f64,
    pub a: f64,
    pub og: f64,
    pub w: f64,
    pub l: f64,
    pub d: f64,
    pub m: f64,
    pub tc: f64,
    pub sh: f64,
    pub ps: f64,
    pub cl: f64,
    pub bm: f64,
    pub bn: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardDesign {
    #[serde(default = "design_version")]
    pub v: i32,
    pub pos: String,
    pub des: String,
    pub c1: String,
    pub c2: String,
    pub pat: i32,
    pub img: Option<String>,
    pub ink: Option<String>,
    pub bd: Option<String>,
    pub fx: i32,
    pub shp: i32,
    pub gl: i32,
    pub c3: Option<String>,
    pub ang: i32,
    pub grad: i32,
    pub pi: i32,
    pub io: i32,
    pub fo: i32,
    pub st: i32,
    pub vg: i32,
    pub fnt: i32,
    pub ns: i32,
    pub ts: i32,
    pub em: i32,
    pub af: i32,
    pub asz: i32,
    pub ab: Option<String>,
    pub ar: Option<String>,
    pub bw: i32,
    pub bs: i32,
    pub sl: i32,
    pub ink2: Option<String>,
    pub fs: i32,
}

pub type FullDesign = CardDesign;

fn design_version() -> i32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardInput {
    pub name: String,
    pub avatar: Option<String>,
    pub game_ava: Option<String>,
    pub stats: CardStats,
    pub design: CardDesign,
    pub ctry: String,
}

pub static PATTERNS: &[&str] = &[
    "Automático", "Rayas", "Puntos", "Diagonal", "Rombos", "Hexágonos", "Ondas",
    "Rayos de luz", "Escamas", "Carbono", "Líneas finas", "Semitono", "Liso",
];

pub static SHAPES: &[&str] = &["Clásica FUT", "Rectangular", "Biselada", "Escudo"];

pub static FXS: &[&str] = &[
    "Ninguno", "Confeti", "Estrellas", "Copos", "Rayos", "Hexágonos", "Ondas",
    "Truenos", "Destellos", "Brasas",
];

pub static GRADS: &[&str] = &["Lineal", "Radial", "Metálico"];

pub static FRAMES: &[&str] = &["Círculo", "Cuadrado", "Hexágono", "Escudo"];

pub static EMBLEMS: &[&str] = &["Pata", "Balón", "Estrella", "Corona", "Rayo", "Escudo", "Ninguno"];

pub static BORDERS: &[&str] = &["Simple", "Doble", "Biselado", "Solo contorno"];

pub static TSHADOWS: &[&str] = &["Ninguna", "Sombra suave", "Relieve", "Contorno"];

pub static STAT_LAYOUTS: &[&str] = &["Dos columnas (FIFA)", "Barras", "Casillas"];

pub static FLAG_STYLES: &[&str] = &["Rectangular", "Redonda"];

pub static NAME_CASES: &[&str] = &["MAYÚSCULAS", "Normal"];

pub const FONT: &str = "\"Open Sans\",\"Segoe UI\",system-ui,sans-serif";
pub static FONTS: &[&str] = &[
    "\"DIN Condensed\",\"Bahnschrift SemiBold Condensed\",\"Roboto Condensed\",\"sans-serif-condensed\",\"Arial Narrow\",\"Oswald\",",
    FONT,
    "Georgia,\"Times New Roman\",serif",
    "Impact,\"Arial Black\",sans-serif",
    "\"Courier New\",monospace",
];

pub static FONT_NAMES: &[&str] = &[
    "FIFA (condensada)", "Clásica", "Serif", "Impact", "Monoespaciada",
];

pub static POSITIONS_UNIQUE: &[&str] = &[
    "POR", "LI", "DFC", "LD", "MCD", "MC", "MCO", "MI", "MD", "EI", "DC",
];

pub static COUNTRIES: &[(&str, &str)] = &[
    ("AR", "Argentina"), ("BR", "Brasil"), ("CL", "Chile"), ("CO", "Colombia"),
    ("PE", "Perú"), ("UY", "Uruguay"), ("PY", "Paraguay"), ("BO", "Bolivia"),
    ("EC", "Ecuador"), ("VE", "Venezuela"), ("MX", "México"), ("US", "Estados Unidos"),
    ("CA", "Canadá"), ("ES", "España"), ("PT", "Portugal"), ("FR", "Francia"),
    ("DE", "Alemania"), ("IT", "Italia"), ("NL", "Países Bajos"), ("BE", "Bélgica"),
    ("AT", "Austria"), ("CH", "Suiza"), ("DK", "Dinamarca"), ("SE", "Suecia"),
    ("NO", "Noruega"), ("FI", "Finlandia"), ("IS", "Islandia"), ("PL", "Polonia"),
    ("CZ", "Chequia"), ("SK", "Eslovaquia"), ("HU", "Hungría"), ("RO", "Rumanía"),
    ("BG", "Bulgaria"), ("GR", "Grecia"), ("TR", "Turquía"), ("UA", "Ucrania"),
    ("RU", "Rusia"), ("RS", "Serbia"), ("HR", "Croacia"), ("SI", "Eslovenia"),
    ("BA", "Bosnia"), ("AL", "Albania"), ("MK", "Macedonia"), ("ME", "Montenegro"),
    ("IE", "Irlanda"), ("GB", "Reino Unido"), ("AU", "Australia"), ("NZ", "Nueva Zelanda"),
    ("JP", "Japón"), ("KR", "Corea del Sur"), ("CN", "China"), ("IN", "India"),
    ("ID", "Indonesia"), ("TH", "Tailandia"), ("VN", "Vietnam"), ("PH", "Filipinas"),
    ("MA", "Marruecos"), ("DZ", "Argelia"), ("TN", "Túnez"), ("EG", "Egipto"),
    ("SN", "Senegal"), ("CI", "Costa de Marfil"), ("GH", "Ghana"), ("CM", "Camerún"),
    ("NG", "Nigeria"), ("ZA", "Sudáfrica"), ("KE", "Kenia"), ("ET", "Etiopía"),
    ("IL", "Israel"), ("SA", "Arabia Saudí"), ("AE", "Emiratos Árabes"), ("QA", "Catar"),
    ("IR", "Irán"), ("IQ", "Irak"), ("AF", "Afganistán"), ("AM", "Armenia"), ("GE", "Georgia"),
];

pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

pub fn safe(value: &Value) -> f64 {
    value.as_f64().filter(|n| n.is_finite()).unwrap_or(0.0)
}

fn finite(n: f64) -> f64 {
    if n.is_finite() { n } else { 0.0 }
}

fn js_string(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(_) => "[object Object]".to_string(),
        None => "undefined".to_string(),
    }
}

pub fn countryName(code: &str) -> &'static str {
    COUNTRIES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n).unwrap_or("")
}

const CTRY_KEY: &str = "pandaCountry";

fn country_file() -> std::path::PathBuf {
    crate::ui::theme::config_dir().join(CTRY_KEY)
}

pub fn setPlayerCountry(code: &str) {
    let c = code.to_uppercase();
    if c.chars().count() != 2 || countryName(&c).is_empty() {
        return;
    }
    let path = country_file();
    if std::fs::read_to_string(&path).map(|saved| saved == c).unwrap_or(false) {
        return;
    }
    let _ = std::fs::write(path, c);
}

pub fn playerCountry() -> String {
    let c = std::fs::read_to_string(country_file())
        .unwrap_or_default()
        .to_uppercase();
    if countryName(&c).is_empty() {
        String::new()
    } else {
        c
    }
}

pub fn zeroStats() -> CardStats {
    CardStats {
        g: 0.0, a: 0.0, og: 0.0, w: 0.0, l: 0.0, d: 0.0, m: 0.0,
        tc: 0.0, sh: 0.0, ps: 0.0, cl: 0.0, bm: 0.0, bn: 0.0,
    }
}

pub fn statsFrom(o: &Value) -> CardStats {
    let r = o.as_object();
    let null = Value::Null;
    let get = |key: &str| r.and_then(|m| m.get(key)).unwrap_or(&null);
    CardStats {
        g: safe(get("g")),
        a: safe(get("a")),
        og: safe(get("og")),
        w: safe(get("w")),
        l: safe(get("l")),
        d: safe(get("d")),
        m: safe(get("m")),
        tc: safe(get("tc")),
        sh: safe(get("sh")),
        ps: safe(get("ps")),
        cl: safe(get("cl")),
        bm: safe(get("bm")),
        bn: safe(get("bn")),
    }
}

impl Default for CardStats {
    fn default() -> Self {
        zeroStats()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PosGroup {
    Gk,
    Def,
    Mid,
    Att,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttrBias {
    pub tir: f64,
    pub pas: f64,
    pub reg: f64,
    pub def: f64,
    pub fis: f64,
    pub rit: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttrResult {
    pub rit: f64,
    pub tir: f64,
    pub pas: f64,
    pub reg: f64,
    pub def: f64,
    pub fis: f64,
    pub media: f64,
}

pub static POS_GROUPS: &[(&str, PosGroup)] = &[
    ("POR", PosGroup::Gk),
    ("LI", PosGroup::Def), ("DFC", PosGroup::Def), ("LD", PosGroup::Def),
    ("MCD", PosGroup::Mid), ("MC", PosGroup::Mid), ("MCO", PosGroup::Mid),
    ("MI", PosGroup::Mid), ("MD", PosGroup::Mid),
    ("EI", PosGroup::Att), ("DC", PosGroup::Att),
];

pub static POS_BIAS: &[AttrBias] = &[
    AttrBias { tir: -9.0, pas: -3.0, reg: -6.0, def: 3.0, fis: 3.0, rit: -3.0 },
    AttrBias { tir: -4.0, pas: 0.0, reg: -2.0, def: 6.0, fis: 2.0, rit: 0.0 },
    AttrBias { tir: -2.0, pas: 4.0, reg: 2.0, def: -1.0, fis: 0.0, rit: 1.0 },
    AttrBias { tir: 5.0, pas: 0.0, reg: 3.0, def: -4.0, fis: 0.0, rit: 1.0 },
];

pub const NO_BIAS: AttrBias = AttrBias {
    tir: 0.0, pas: 0.0, reg: 0.0, def: 0.0, fis: 0.0, rit: 0.0,
};

pub struct AttrDeps {
    pub clamp: fn(f64, f64, f64) -> f64,
    pub round: fn(f64) -> f64,
    pub safe: fn(f64) -> f64,
    pub pos_groups: &'static [(&'static str, PosGroup)],
    pub pos_bias: &'static [AttrBias],
    pub no_bias: AttrBias,
}

pub const ATTR_DEPS: AttrDeps = AttrDeps {
    clamp: clamp,
    round: js_round,
    safe: finite,
    pos_groups: POS_GROUPS,
    pos_bias: POS_BIAS,
    no_bias: NO_BIAS,
};

pub fn computeAttrsCore(s: &CardStats, pos: Option<&str>, deps: &AttrDeps) -> AttrResult {
    let clamp = deps.clamp;
    let round = deps.round;
    let safe = deps.safe;
    let m = safe(s.m);
    let g = safe(s.g);
    let a = safe(s.a);
    let og = safe(s.og);
    let w = safe(s.w);
    let l = safe(s.l);
    let dr = safe(s.d);

    let gpg = (g + 5.0 * 0.22) / (m + 5.0);
    let apg = (a + 5.0 * 0.14) / (m + 5.0);
    let contrib = (g + a - og + 5.0 * 0.30) / (m + 5.0);
    let win_rate = (w + 0.5 * dr + 6.0 * 0.5) / (m + 6.0);
    let loss_rate = (l + 6.0 * 0.35) / (m + 6.0);

    let bn = safe(s.bn);
    let tracked = bn > 0.0 && safe(s.tc) > 0.0;
    let mut shots_per = 0.7 + 3.8 * gpg;
    let mut kicks_per = 6.0 + 7.0 * clamp(contrib, 0.0, 1.6) + 6.0 * (1.0 - loss_rate);
    let mut poss_per = 20000.0 + 70000.0 * win_rate;
    let mut clear_per = 0.5 + 6.0 * win_rate * (1.0 - loss_rate);
    let mut top_speed = 0.7 + 0.6 * win_rate;
    if tracked {
        shots_per = safe(s.sh) / bn;
        kicks_per = safe(s.tc) / bn;
        poss_per = safe(s.ps) / bn;
        clear_per = safe(s.cl) / bn;
        top_speed = safe(s.bm) / 1000.0;
    }

    let q = |x: f64, r: f64| clamp(x / r, 0.0, 1.15);
    let s_g = q(gpg, 0.6);
    let s_a = q(apg, 0.4);
    let s_contrib = q(contrib, 0.8);
    let s_win = q(win_rate, 1.0);
    let s_loss = q(loss_rate, 1.0);
    let s_shots = q(shots_per, 2.4);
    let s_kicks = q(kicks_per, 20.0);
    let s_poss = q(poss_per, 90000.0);
    let s_clear = q(clear_per, 8.0);
    let s_speed = q(top_speed, 1.3);
    let s_exp = q(m, 50.0);

    let tir_q = 0.42 * s_g + 0.28 * s_shots + 0.18 * s_contrib + 0.12 * s_win;
    let pas_q = 0.36 * s_kicks + 0.22 * s_a + 0.22 * s_win + 0.20 * s_contrib;
    let reg_q = 0.34 * s_kicks + 0.26 * s_poss + 0.20 * s_contrib + 0.20 * s_win;
    let def_q = 0.38 * s_clear + 0.32 * (1.0 - s_loss) + 0.20 * s_win + 0.10 * s_exp;
    let fis_q = 0.40 * s_speed + 0.24 * s_contrib + 0.22 * s_win + 0.14 * s_exp;
    let rit_q = 0.30 * s_contrib + 0.26 * s_g + 0.22 * s_a + 0.22 * s_win;

    let target = |qy: f64| clamp(round(30.0 + 67.0 * clamp(qy, 0.0, 1.15)), 25.0, 99.0);

    let played = m + bn * 0.4;
    let conf = clamp(played / (played + 9.0), 0.0, 1.0) * clamp(played / 2.5, 0.0, 1.0);
    const UNPROVEN: f64 = 40.0;
    let settle = |qy: f64, b: f64| clamp(round(UNPROVEN + (target(qy) + b - UNPROVEN) * conf), 1.0, 99.0);

    let upper = pos.unwrap_or("").to_uppercase();
    let group = deps.pos_groups.iter().find(|(key, _)| *key == upper).map(|(_, g)| *g);
    let bias = match group {
        Some(g) => deps.pos_bias[g as usize],
        None => deps.no_bias,
    };

    let tir = settle(tir_q, bias.tir);
    let pas = settle(pas_q, bias.pas);
    let reg = settle(reg_q, bias.reg);
    let def = settle(def_q, bias.def);
    let fis = settle(fis_q, bias.fis);
    let rit = settle(rit_q, bias.rit);
    let media = clamp(round((tir + pas + reg + def + fis + rit) / 6.0), 1.0, 99.0);

    AttrResult { rit, tir, pas, reg, def, fis, media }
}

fn attrKey(s: &CardStats, pos: Option<&str>) -> String {
    format!("{}|{}", pos.unwrap_or(""), serde_json::to_string(s).unwrap_or_default())
}

static ATTR_CACHE: OnceLock<RwLock<HashMap<String, AttrResult>>> = OnceLock::new();
const ATTR_CACHE_MAX: usize = 4000;

pub fn computeAttrs(s: &CardStats, pos: Option<&str>) -> AttrResult {
    let cache = ATTR_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    let key = attrKey(s, pos);
    if let Some(hit) = cache.read().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return *hit;
    }
    let res = computeAttrsCore(s, pos, &ATTR_DEPS);
    let mut cache = cache.write().unwrap_or_else(|e| e.into_inner());
    if cache.len() >= ATTR_CACHE_MAX {
        cache.clear();
    }
    cache.insert(key, res);
    res
}

pub fn defaultDesign() -> FullDesign {
    let g = designOf("rare_gold");
    FullDesign {
        v: 1,
        pos: "MC".to_string(),
        des: "rare_gold".to_string(),
        c1: g.c1.to_string(),
        c2: g.c2.to_string(),
        pat: 0,
        img: None,
        ink: None,
        bd: None,
        fx: 0,
        shp: 0,
        gl: 50,
        c3: None,
        ang: 70,
        grad: 2,
        pi: 50,
        io: 26,
        fo: -1,
        st: 50,
        vg: 50,
        fnt: 0,
        ns: 0,
        ts: 0,
        em: 0,
        af: 0,
        asz: 100,
        ab: None,
        ar: None,
        bw: 3,
        bs: 0,
        sl: 0,
        ink2: None,
        fs: 0,
    }
}

pub static LEGACY: &[(&str, &str)] = &[
    ("bronze", "cd7f4b/6b3d1c"), ("silver", "e2e6ec/8f98a4"), ("gold", "f7e08a/a97b12"),
    ("icon", "f4f6fb/aeb8cc"), ("hero", "ff9ad2/7a24c9"), ("totw", "5a6478/10141c"),
    ("toty", "132a6b/050a1e"), ("tots", "f2c94c/7a5200"), ("futbirthday", "ff5db1/4a0d3a"),
    ("flashback", "e0553f/3a0d12"), ("rulebreakers", "ff8a3d/1a130a"),
    ("headliners", "c9ccd6/3a2b5a"), ("ucl", "11224e/050a18"), ("otw", "3a3f47/05060a"),
    ("shapeshifters", "ff7ac8/2a6cff"), ("winter", "bfe6ff/2b5f9e"), ("ice", "dff4ff/7fb8d8"),
    ("scream", "8cff6b/5a1a6b"), ("centurions", "d8d8d8/111318"), ("titans", "ffcf6a/5a3a0a"),
    ("thunder", "5ad8ff/0a1a3a"), ("futurestars", "5ce1c4/0a3a3a"),
    ("radioactive", "c6ff3d/12240a"), ("elite", "4be3c0/0d7f8c"), ("fire", "ff7a2b/4a0000"),
    ("retro", "f0c060/7a4a10"),
];

fn is_hex_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

pub fn sanitizeDesign(o: &Value) -> FullDesign {
    let d = defaultDesign();
    let Some(r) = o.as_object() else {
        return d;
    };

    let hex = |value: Option<&Value>, fallback: Option<&str>| -> Option<String> {
        match value.and_then(Value::as_str) {
            Some(s) if is_hex_color(s) => Some(s.to_string()),
            _ => fallback.map(str::to_string),
        }
    };
    let num = |key: &str, lo: f64, hi: f64, fb: f64| -> i32 {
        match r.get(key).and_then(Value::as_f64) {
            Some(v) if v.is_finite() => clamp(js_round(v), lo, hi) as i32,
            _ => fb as i32,
        }
    };
    let color = |key: &str, fallback: &str| -> String {
        hex(r.get(key), Some(fallback)).unwrap_or_else(|| fallback.to_string())
    };

    let upper_pos = js_string(r.get("pos")).to_uppercase();
    let pos = if POSITIONS_UNIQUE.contains(&upper_pos.as_str()) {
        upper_pos
    } else {
        d.pos.clone()
    };

    let raw_des = js_string(r.get("des"));
    let aliased = DESIGN_ALIAS.iter().find(|e| e.0 == raw_des.as_str()).map(|e| e.1).unwrap_or(&raw_des);
    let des = if DESIGNS.iter().any(|x| x.id == aliased) {
        aliased.to_string()
    } else {
        d.des.clone()
    };
    let def = designOf(&des);

    let img = r
        .get("img")
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("data:image/") && s.len() <= 400000)
        .map(str::to_string);

    let mut c1 = color("c1", def.c1);
    let mut c2 = color("c2", def.c2);
    if r.get("grad").is_none() && des != "auto" {
        let key = format!("{}/{}", c1, c2).replace('#', "").to_lowercase();
        let legacy = LEGACY.iter().find(|e| e.0 == des.as_str()).map(|e| e.1).unwrap_or("");
        if legacy == key.as_str() || (des == "gold" && key == "f5d76e/8a5a12") {
            c1 = def.c1.to_string();
            c2 = def.c2.to_string();
        }
    }

    FullDesign {
        v: 1,
        pos,
        des,
        c1,
        c2,
        pat: num("pat", 0.0, (PATTERNS.len() - 1) as f64, 0.0),
        img,
        ink: hex(r.get("ink"), None),
        bd: hex(r.get("bd"), None),
        fx: num("fx", 0.0, (FXS.len() - 1) as f64, 0.0),
        shp: num("shp", 0.0, (SHAPES.len() - 1) as f64, 0.0),
        gl: num("gl", 0.0, 100.0, 50.0),
        c3: hex(r.get("c3"), None),
        ang: num("ang", 0.0, 360.0, 70.0),
        grad: num("grad", 0.0, (GRADS.len() - 1) as f64, 2.0),
        pi: num("pi", 0.0, 100.0, 50.0),
        io: num("io", 0.0, 100.0, 26.0),
        fo: num("fo", -1.0, 100.0, -1.0),
        st: num("st", 0.0, 100.0, 50.0),
        vg: num("vg", 0.0, 100.0, 50.0),
        fnt: num("fnt", 0.0, (FONTS.len() - 1) as f64, 0.0),
        ns: num("ns", 0.0, 1.0, 0.0),
        ts: num("ts", 0.0, (TSHADOWS.len() - 1) as f64, 0.0),
        em: num("em", 0.0, (EMBLEMS.len() - 1) as f64, 0.0),
        af: num("af", 0.0, (FRAMES.len() - 1) as f64, 0.0),
        asz: num("asz", 60.0, 115.0, 100.0),
        ab: hex(r.get("ab"), None),
        ar: hex(r.get("ar"), None),
        bw: num("bw", 1.0, 8.0, 3.0),
        bs: num("bs", 0.0, (BORDERS.len() - 1) as f64, 0.0),
        sl: num("sl", 0.0, (STAT_LAYOUTS.len() - 1) as f64, 0.0),
        ink2: hex(r.get("ink2"), None),
        fs: num("fs", 0.0, (FLAG_STYLES.len() - 1) as f64, 0.0),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignDef {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub c1: &'static str,
    pub c2: &'static str,
    pub c3: &'static str,
    pub text: &'static str,
    pub text2: &'static str,
    pub border: &'static str,
    pub base: i32,
    pub fx: i32,
    pub tex: i32,
    pub fo: i32,
    pub file: Option<&'static str>,
    pub text_low: Option<&'static str>,
}

const fn mk(
    id: &'static str,
    name: &'static str,
    group: &'static str,
    base: i32,
    c1: &'static str,
    c2: &'static str,
    c3: &'static str,
    text: &'static str,
    text2: &'static str,
    border: &'static str,
    fx: i32,
    tex: i32,
    fo: i32,
) -> DesignDef {
    DesignDef { id, name, group, base, c1, c2, c3, text, text2, border, fx, tex, fo, file: None, text_low: None }
}

const fn mk_a(
    id: &'static str,
    name: &'static str,
    group: &'static str,
    base: i32,
    c1: &'static str,
    c2: &'static str,
    text: &'static str,
    text_low: &'static str,
) -> DesignDef {
    DesignDef {
        id, name, group, base, c1, c2,
        c3: text, text: text, text2: text, border: text,
        fx: 0, tex: 0, fo: 0,
        file: Some(id), text_low: Some(text_low),
    }
}

pub const G_SPECIAL: &str = "Especial";
pub const G_CLASSIC: &str = "Clásicas";
pub const G_TEAMS: &str = "Equipos del año";
pub const G_CUPS: &str = "Torneos";
pub const G_EVENTS: &str = "Eventos";

pub const CARD_BG_BASE: &str =
    "https://raw.githubusercontent.com/ilyasmohamed/fut-card-creator/master/assets/19/cards/";

pub static DESIGN_BG: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();

pub fn design_bg() -> &'static RwLock<HashMap<String, String>> {
    DESIGN_BG.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn bgSrc(def: &DesignDef) -> Option<String> {
    if let Some(bg) = design_bg().read().unwrap_or_else(|e| e.into_inner()).get(def.id) {
        if !bg.is_empty() {
            return Some(bg.clone());
        }
    }
    def.file.map(|file| format!("{}{}.png", CARD_BG_BASE, file))
}

pub static DESIGNS: &[DesignDef] = &[
    mk("auto", "Auto (según la media)", G_SPECIAL, 0, "#ebd98f", "#f2d778", "#4a3306", "#4a3306", "#4a3306", "#4a3306", 0, 0, 0),
    mk_a("common_bronze", "Bronce común", "Clásicas", 1, "#886d4f", "#977752", "#f3f0ed", "#15110b"),
    mk_a("common_silver", "Plata común", "Clásicas", 2, "#818687", "#898e90", "#121213", "#131414"),
    mk_a("common_gold", "Oro común", "Clásicas", 3, "#b39d5f", "#c3ab66", "#2e2208", "#2e2208"),
    mk_a("rare_bronze", "Bronce raro", "Clásicas", 4, "#edc490", "#d8ac78", "#221c14", "#1f1912"),
    mk_a("rare_silver", "Plata raro", "Clásicas", 5, "#b9c0c4", "#a3a9ad", "#1a1b1c", "#181919"),
    mk_a("rare_gold", "Oro raro", "Clásicas", 6, "#ebd98f", "#f2d778", "#4a3306", "#4a3306"),
    mk_a("if_bronze", "En forma bronce", "Clásicas", 7, "#221a13", "#201811", "#e0b184", "#e0b184"),
    mk_a("if_silver", "En forma plata", "Clásicas", 8, "#161a1f", "#14181c", "#dbe3ee", "#dbe3ee"),
    mk_a("if_gold", "En forma oro", "Clásicas", 9, "#1c170d", "#19150b", "#ecce72", "#ecce72"),
    mk_a("toty", "TOTY", G_TEAMS, 10, "#6c6d57", "#030d23", "#e9d08a", "#e9d08a"),
    mk_a("toty_nominees", "TOTY nominados", G_TEAMS, 11, "#010c58", "#000d71", "#e8efff", "#e8efff"),
    mk_a("legend", "Leyenda", "Especiales", 12, "#fcfbf7", "#e1ddd3", "#3a3015", "#3a3015"),
    mk_a("hero", "Héroe", "Especiales", 13, "#342067", "#221740", "#ebe9f2", "#e9e8ec"),
    mk_a("flashback", "Flashback", "Especiales", 14, "#a98051", "#627060", "#18110b", "#f1f1ef"),
    mk_a("headliners", "Headliners", "Especiales", 15, "#dd6005", "#941146", "#f6efe6", "#f7e7ec"),
    mk_a("record_breaker", "Rompe récords", "Especiales", 16, "#622c4f", "#600001", "#e9e7f1", "#f1e6e6"),
    mk_a("award_winner", "Ganador de premio", "Especiales", 17, "#702ed8", "#3e1284", "#f1eafc", "#ece8f4"),
    mk_a("pro_player", "Pro Player", "Especiales", 18, "#1ea997", "#2baa9c", "#021715", "#071a18"),
    mk_a("carniball", "Carniball", "Especiales", 19, "#bad242", "#de085e", "#111c0f", "#fce7ef"),
    mk_a("fut_swap_rewards", "Recompensas FUT Swap", "Especiales", 20, "#211310", "#020102", "#eaeae7", "#e6e6e6"),
    mk_a("sbc", "SBC", "Especiales", 21, "#a42ba3", "#6e116d", "#f6eaf6", "#f1e8f1"),
    mk_a("sbc_premium", "SBC premium", "Especiales", 22, "#2e72bc", "#661369", "#eaf2f9", "#f0e8f1"),
    mk_a("future_stars", "Future Stars", G_EVENTS, 23, "#3c0d40", "#1a0c27", "#eceaec", "#e8e7ea"),
    mk_a("future_stars_nominees", "Future Stars nominados", G_EVENTS, 24, "#33063d", "#190b27", "#eae6ec", "#e8e7ea"),
    mk_a("futties", "FUTTIES", G_EVENTS, 25, "#d74a9c", "#ca3b88", "#1f0b17", "#faecf4"),
    mk_a("futties_winner", "FUTTIES ganador", G_EVENTS, 26, "#d62d83", "#711544", "#1f0714", "#f2e8ed"),
    mk_a("champion_bronze", "Campeón bronce", G_EVENTS, 27, "#af5e47", "#500908", "#f6e8e8", "#eee6e6"),
    mk_a("champion_silver", "Campeón plata", G_EVENTS, 28, "#ae7272", "#500909", "#f5e8e8", "#eee6e6"),
    mk_a("champion_gold", "Campeón oro", G_EVENTS, 29, "#bc7149", "#500908", "#f6e8e8", "#eee6e6"),
    mk_a("motm", "Jugador del partido", G_EVENTS, 30, "#eb6f1e", "#e07018", "#211003", "#201104"),
    mk_a("potm_pl", "Jugador del mes (Premier)", G_EVENTS, 31, "#3e084d", "#2a0231", "#ece6ee", "#eae6eb"),
    mk_a("potm_bundesliga", "Jugador del mes (Bundesliga)", G_EVENTS, 32, "#c20c19", "#6f040c", "#fae7e8", "#f2e6e7"),
    mk_a("ucl_common", "Champions común", G_CUPS, 33, "#04258c", "#030670", "#e6e9f4", "#e6e7f2"),
    mk_a("ucl_rare", "Champions raro", G_CUPS, 34, "#03248a", "#030670", "#e6e9f4", "#e6e6f2"),
    mk_a("ucl_motm", "Champions jugador del partido", G_CUPS, 35, "#0c125b", "#07124d", "#e8eaf1", "#e6e7ee"),
    mk_a("ucl_live", "Champions en vivo", G_CUPS, 36, "#092467", "#020840", "#e6e8ef", "#e6e6ec"),
    mk_a("ucl_sbc", "Champions SBC", G_CUPS, 37, "#981eb4", "#241153", "#f3e8f7", "#eae7ee"),
    mk_a("ucl_tott", "Champions equipo de la jornada", G_CUPS, 38, "#0b438a", "#090d6f", "#e6ecf2", "#e6e7f1"),
    mk_a("europa_league", "Europa League", G_CUPS, 39, "#1a1a1a", "#161616", "#ffb02e", "#ffb02e"),
    mk_a("europa_league_motm", "Europa League jugador del partido", G_CUPS, 40, "#1a1a1a", "#fe9d08", "#ffb02e", "#1c1300"),
    mk_a("europa_league_live", "Europa League en vivo", G_CUPS, 41, "#1c1711", "#060504", "#ffb02e", "#ffb02e"),
    mk_a("europa_league_sbc", "Europa League SBC", G_CUPS, 42, "#e99609", "#f99300", "#201501", "#231500"),
    mk_a("europa_league_tott", "Europa League equipo de la jornada", G_CUPS, 43, "#181614", "#060504", "#ffb02e", "#ffb02e"),
];

pub static DESIGN_ALIAS: &[(&str, &str)] = &[
    ("bronze", "rare_bronze"), ("silver", "rare_silver"), ("gold", "rare_gold"),
    ("icon", "legend"), ("totw", "if_gold"), ("tots", "champion_gold"),
    ("ucl", "ucl_rare"), ("uel", "europa_league"), ("libertadores", "toty_nominees"),
    ("sudamericana", "pro_player"), ("copaamerica", "ucl_common"),
    ("futbirthday", "futties_winner"), ("rulebreakers", "motm"), ("otw", "if_silver"),
    ("shapeshifters", "sbc_premium"), ("winter", "rare_silver"), ("ice", "common_silver"),
    ("scream", "pro_player"), ("centurions", "if_silver"), ("titans", "rare_gold"),
    ("thunder", "ucl_live"), ("futurestars", "future_stars"),
    ("radioactive", "future_stars"), ("elite", "pro_player"), ("fire", "motm"),
    ("retro", "common_gold"),
];

pub fn designOf(id: &str) -> &'static DesignDef {
    let rid = DESIGN_ALIAS.iter().find(|e| e.0 == id).map(|e| e.1).unwrap_or(id);
    DESIGNS
        .iter()
        .find(|d| d.id == rid)
        .or_else(|| DESIGNS.iter().find(|d| d.id == "rare_gold"))
        .unwrap_or(&DESIGNS[0])
}

pub fn tierFor(media: f64) -> &'static DesignDef {
    let id = if media < 58.0 {
        "rare_bronze"
    } else if media < 72.0 {
        "rare_silver"
    } else {
        "rare_gold"
    };
    designOf(id)
}

pub fn applyDesignPreset(d: &mut FullDesign, id: &str) {
    let def = designOf(id);
    d.des = def.id.to_string();
    d.c1 = def.c1.to_string();
    d.c2 = def.c2.to_string();
    d.ink = None;
    d.ink2 = None;
}

