use super::glyphs::Font;
use std::path::Path;

const FACES: &[(&str, &str, &str)] = &[
    ("Open Sans", "", ""),
    ("Segoe UI", "segoeui", "segoeuib"),
    ("Arial", "arial", "arialbd"),
    ("Verdana", "verdana", "verdanab"),
    ("Tahoma", "tahoma", "tahomabd"),
    ("Trebuchet MS", "trebuc", "trebucbd"),
    ("Calibri", "calibri", "calibrib"),
    ("Roboto", "Roboto-Regular", "Roboto-Bold"),
    ("system-ui", "segoeui", "segoeuib"),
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
        9..=12 => ("serif", "DejaVuSerif"),
        13..=17 => ("monospace", "DejaVuSansMono"),
        _ => ("sans-serif", "DejaVuSans"),
    }
}
fn read(p: &Path) -> Option<Font> {
    if std::fs::metadata(p).ok()?.len() > 32 * 1024 * 1024 {
        return None;
    }
    Font::load(&std::fs::read(p).ok()?).ok()
}
fn resolve(index: usize, bold: bool) -> Option<Font> {
    let &(_, reg, heavy) = FACES.get(index)?;
    let filename = if bold { heavy } else { reg };
    let family = generic(index).0;
    let root = Path::new(&std::env::var_os("WINDIR")?).join("Fonts");
    let default = match family {
        "serif" => {
            if bold {
                "timesbd"
            } else {
                "times"
            }
        }
        "monospace" => {
            if bold {
                "consolab"
            } else {
                "consola"
            }
        }
        _ => {
            if bold {
                "segoeuib"
            } else {
                "segoeui"
            }
        }
    };
    for stem in [filename, reg, default] {
        if let Some(f) = read(&root.join(format!("{stem}.ttf"))) {
            return Some(f);
        }
    }
    None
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
