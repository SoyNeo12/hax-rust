use super::glyphs::Font;
use std::{
    cell::{OnceCell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
};

const FACES: &[(&str, &str, &str)] = &[
    ("Open Sans", "", ""),
    ("Segoe UI", "segoeui", "segoeuib"),
    ("Arial", "arial", "arialbd"),
    ("Verdana", "verdana", "verdanab"),
    ("Tahoma", "tahoma", "tahomabd"),
    ("Trebuchet MS", "trebuc", "trebucbd"),
    ("Calibri", "calibri", "calibrib"),
    ("Roboto", "Roboto-Regular", "Roboto-Bold"),
    ("Georgia", "georgia", "georgiab"),
    ("Times New Roman", "times", "timesbd"),
    ("Palatino", "pala", "palab"),
    ("serif", "times", "timesbd"),
    ("Cascadia Code", "CascadiaCode", "CascadiaCode"),
    ("Consolas", "consola", "consolab"),
    ("Courier New", "cour", "courbd"),
    ("Lucida Console", "lucon", "lucon"),
    ("monospace", "consola", "consolab"),
    ("Impact", "impact", "impact"),
    ("Comic Sans MS", "comic", "comicbd"),
    ("cursive", "comic", "comicbd"),
    ("fantasy", "impact", "impact"),
];
fn generic(index: usize) -> (&'static str, &'static str) {
    match index {
        8..=11 => ("serif", "DejaVuSerif"),
        12..=16 => ("monospace", "DejaVuSansMono"),
        _ => ("sans-serif", "DejaVuSans"),
    }
}
fn read(p: &Path) -> Option<Font> {
    if std::fs::metadata(p).ok()?.len() > 32 * 1024 * 1024 {
        return None;
    }
    Font::load(&std::fs::read(p).ok()?).ok()
}
#[cfg(windows)]
fn resolve(index: usize, bold: bool) -> Option<Font> {
    let &(_, reg, heavy) = FACES.get(index)?;
    let filename = if bold { heavy } else { reg };
    let root = Path::new(&std::env::var_os("WINDIR")?).join("Fonts");
    let default = match (generic(index).0, bold) {
        ("serif", true) => "timesbd",
        ("serif", false) => "times",
        ("monospace", true) => "consolab",
        ("monospace", false) => "consola",
        (_, true) => "segoeuib",
        (_, false) => "segoeui",
    };
    for stem in [filename, reg, default] {
        if let Some(f) = read(&root.join(format!("{stem}.ttf"))) {
            return Some(f);
        }
    }
    None
}

#[cfg(not(windows))]
fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program)
        .args(args)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let text = text.trim();
    (output.status.success() && !text.is_empty()).then(|| text.to_owned())
}

#[cfg(not(windows))]
fn fc_match(pattern: &str) -> Option<PathBuf> {
    command_output("fc-match", &["-f", "%{file}", pattern]).map(PathBuf::from)
}

#[cfg(not(windows))]
fn resolve(index: usize, bold: bool) -> Option<Font> {
    let &(name, _, _) = FACES.get(index)?;
    let family = name.to_owned();
    let weight = if bold { "bold" } else { "regular" };
    let family = family.replace('-', "\\-");
    read(&fc_match(&format!("{family}:{weight}"))?)
}

const FALLBACK_SLOTS: usize = 8;
const FALLBACK_CHARS: usize = 4096;

#[cfg(windows)]
fn candidates(_c: char) -> Vec<PathBuf> {
    let Some(root) = std::env::var_os("WINDIR") else {
        return Vec::new();
    };
    let root = Path::new(&root).join("Fonts");
    [
        "seguisym.ttf",
        "seguiemj.ttf",
        "segoeui.ttf",
        "msyh.ttc",
        "YuGothM.ttc",
        "malgun.ttf",
    ]
    .iter()
    .map(|name| root.join(name))
    .collect()
}

#[cfg(not(windows))]
fn candidates(c: char) -> Vec<PathBuf> {
    fc_match(&format!(
        "sans:charset={:x}:color=false:scalable=true",
        u32::from(c)
    ))
    .into_iter()
    .collect()
}

#[derive(Default)]
pub(super) struct Fallbacks {
    faces: [OnceCell<(PathBuf, Font)>; FALLBACK_SLOTS],
    chars: RefCell<HashMap<char, Option<usize>>>,
}

impl Fallbacks {
    pub(super) fn find(&self, c: char) -> Option<&Font> {
        let cached = self.chars.borrow().get(&c).copied();
        let slot = match cached {
            Some(slot) => slot,
            None => {
                let slot = self.search(c);
                let mut chars = self.chars.borrow_mut();
                if chars.len() >= FALLBACK_CHARS {
                    chars.clear();
                }
                chars.insert(c, slot);
                slot
            }
        };
        self.faces[slot?].get().map(|(_, font)| font)
    }

    fn search(&self, c: char) -> Option<usize> {
        let loaded = self
            .faces
            .iter()
            .position(|face| face.get().is_some_and(|(_, font)| font.has(c)));
        if loaded.is_some() {
            return loaded;
        }
        for path in candidates(c) {
            if self
                .faces
                .iter()
                .any(|face| face.get().is_some_and(|(p, _)| *p == path))
            {
                continue;
            }
            let Some(font) = read(&path).filter(|font| font.has(c)) else {
                continue;
            };
            let slot = self.faces.iter().position(|face| face.get().is_none())?;
            let _ = self.faces[slot].set((path, font));
            return Some(slot);
        }
        None
    }
}

pub(super) fn load(index: usize) -> Option<(Font, Font)> {
    if index == 0 {
        return None;
    }
    let regular = resolve(index, false).or_else(|| {
        (generic(index).0 == "monospace")
            .then(|| Font::load(super::paint::SYMBOL_FONT).ok())
            .flatten()
    })?;
    let bold = resolve(index, true).unwrap_or_else(|| regular.clone());
    Some((regular, bold))
}
