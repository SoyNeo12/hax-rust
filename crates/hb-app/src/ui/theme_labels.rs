pub const VAR_LABELS: &[(&str, &str)] = &[
    ("--panda-accent", "Acento"),
    ("--panda-accent-rgb", "Acento RGB"),
    ("--panda-accent-bright", "Títulos destacados"),
    ("--panda-btn-a", "Botón"),
    ("--panda-btn-a-rgb", "Botón RGB"),
    ("--panda-btn-b", "Botón oscuro"),
    ("--panda-btn-hover-a", "Botón hover"),
    ("--panda-btn-hover-b", "Botón hover oscuro"),
    ("--panda-ok-b", "Confirmar"),
    ("--panda-green-a", "Verde A"),
    ("--panda-green-b", "Verde B"),
    ("--panda-red-a", "Rojo A"),
    ("--panda-red-b", "Rojo B"),
    ("--panda-panel-a", "Panel A"),
    ("--panda-panel-b", "Panel B"),
    ("--panda-panel2-a", "Panel 2A"),
    ("--panda-panel2-b", "Panel 2B"),
    ("--panda-panel3-a", "Panel 3A"),
    ("--panda-panel3-mid", "Panel 3 medio"),
    ("--panda-panel3-b", "Panel 3B"),
    ("--panda-panel4-a", "Panel 4A"),
    ("--panda-panel4-b", "Panel 4B"),
    ("--panda-panel5-a", "Panel 5A"),
    ("--panda-panel5-b", "Panel 5B"),
    ("--panda-input", "Input fondo"),
    ("--panda-input-soft", "Input suave"),
    ("--panda-chip", "Chip"),
    ("--panda-text", "Texto"),
    ("--panda-text-head", "Texto título"),
    ("--panda-text-soft", "Texto suave"),
    ("--panda-text-dim", "Texto tenue"),
    ("--panda-text-mid", "Texto medio"),
    ("--panda-text-muted", "Texto apagado"),
    ("--panda-gold", "Dorado"),
    ("--panda-cover-rgb", "Fondo cover RGB"),
    ("--panda-strong-rgb", "Fondo strong RGB"),
    ("--panda-replay-rgb", "Fondo replay RGB"),
    ("--panda-loader-rgb", "Fondo loader RGB"),
    ("--panda-body-a", "Body A"),
    ("--panda-body-b", "Body B"),
    ("--panda-body-c", "Body C"),
    ("--panda-head-a", "Header A"),
    ("--panda-head-a-rgb", "Header A RGB"),
    ("--panda-head-b", "Header B"),
    ("--panda-head-b-rgb", "Header B RGB"),
    ("--panda-head-c", "Header C"),
    ("--panda-head-c-rgb", "Header C RGB"),
    ("--panda-music-a", "Música A"),
    ("--panda-music-b", "Música B"),
    ("--panda-music-h-a", "Música hover A"),
    ("--panda-music-h-a-rgb", "Música hover A RGB"),
    ("--panda-music-h-b", "Música hover B"),
    ("--panda-music-h-b-rgb", "Música hover B RGB"),
    ("--panda-focus", "Foco"),
    ("--panda-focus-rgb", "Foco RGB"),
];

pub const EDITOR_LABELS: &[(&str, &str)] = &[
    ("--panda-accent", "Color de acento"),
    ("--panda-accent-bright", "Títulos destacados"),
    ("--panda-focus", "Foco"),
    ("--panda-btn-a", "Botón principal"),
    ("--panda-btn-b", "Botón oscuro"),
    ("--panda-btn-hover-a", "Botón al pasar"),
    ("--panda-btn-hover-b", "Botón al pasar (2)"),
    ("--panda-ok-b", "Botón confirmar"),
    ("--panda-text", "Texto"),
    ("--panda-text-head", "Títulos"),
    ("--panda-text-soft", "Texto suave"),
    ("--panda-text-dim", "Texto tenue"),
    ("--panda-text-mid", "Texto medio"),
    ("--panda-text-muted", "Texto apagado"),
    ("--panda-panel-a", "Panel · fondo"),
    ("--panda-panel-b", "Panel · borde"),
    ("--panda-panel2-a", "Panel 2 · fondo"),
    ("--panda-panel2-b", "Panel 2 · borde"),
    ("--panda-panel3-a", "Panel 3 · fondo"),
    ("--panda-panel3-mid", "Panel 3 · medio"),
    ("--panda-panel3-b", "Panel 3 · borde"),
    ("--panda-panel4-a", "Panel 4 · fondo"),
    ("--panda-panel4-b", "Panel 4 · borde"),
    ("--panda-panel5-a", "Panel 5 · fondo"),
    ("--panda-panel5-b", "Panel 5 · borde"),
    ("--panda-body-a", "Fondo página · arriba"),
    ("--panda-body-b", "Fondo página · medio"),
    ("--panda-body-c", "Fondo página · abajo"),
    ("--panda-cover-rgb", "Tapa de fondo"),
    ("--panda-strong-rgb", "Fondo fuerte"),
    ("--panda-replay-rgb", "Fondo replay"),
    ("--panda-loader-rgb", "Indicador de carga"),
    ("--panda-input", "Cajas de texto"),
    ("--panda-input-soft", "Cajas de texto suaves"),
    ("--panda-chip", "Etiquetas"),
    ("--panda-green-a", "Verde · claro"),
    ("--panda-green-b", "Verde · oscuro"),
    ("--panda-red-a", "Rojo · claro"),
    ("--panda-red-b", "Rojo · oscuro"),
    ("--panda-gold", "Dorado"),
    ("--panda-head-a", "Header · arriba"),
    ("--panda-head-b", "Header · medio"),
    ("--panda-head-c", "Header · abajo"),
    ("--panda-music-a", "Reproductor · fondo"),
    ("--panda-music-b", "Reproductor · oscuro"),
    ("--panda-music-h-a", "Reproductor hover 1"),
    ("--panda-music-h-b", "Reproductor hover 2"),
];

pub const VAR_HINTS: &[(&str, &str)] = &[
    ("--panda-accent", "Color principal de la interfaz y de los resaltes."),
    (
        "--panda-accent-bright",
        "Versión clara del acento: se usa en títulos y controles destacados.",
    ),
    ("--panda-focus", "Resplandor/borde al enfocar botones y campos."),
    (
        "--panda-btn-a",
        "Fondo superior del botón (Jugar, Crear sala…).",
    ),
    ("--panda-btn-b", "Fondo inferior del botón (degradado)."),
    ("--panda-btn-hover-a", "Fondo superior al pasar el mouse."),
    ("--panda-btn-hover-b", "Fondo inferior al pasar el mouse."),
    (
        "--panda-ok-b",
        "Fondo de los botones de confirmar (Listo, Aceptar).",
    ),
    ("--panda-text", "Color del texto común."),
    ("--panda-text-head", "Color de los títulos."),
    ("--panda-text-soft", "Color del texto secundario."),
    ("--panda-text-dim", "Color del texto tenue (menos importante)."),
    ("--panda-text-mid", "Color del texto en campos y etiquetas."),
    ("--panda-text-muted", "Texto casi invisible, para avisos menores."),
    ("--panda-panel-a", "Fondo superior de los paneles."),
    ("--panda-panel-b", "Fondo inferior ± borde de los paneles."),
    ("--panda-panel2-a", "Fondo de los paneles secundarios."),
    ("--panda-panel2-b", "Borde de los paneles secundarios."),
    ("--panda-panel3-a", "Fondo de los paneles internos."),
    (
        "--panda-panel3-mid",
        "Tono medio dentro de los paneles internos.",
    ),
    ("--panda-panel3-b", "Borde de los paneles internos."),
    ("--panda-panel4-a", "Fondo de listas (sala, jugadores)."),
    ("--panda-panel4-b", "Borde de las listas."),
    ("--panda-panel5-a", "Fondo de los detalles/avisos."),
    ("--panda-panel5-b", "Borde de los detalles/avisos."),
    ("--panda-body-a", "Fondo superior de toda la página."),
    ("--panda-body-b", "Tono medio del fondo de la página."),
    ("--panda-body-c", "Fondo inferior de la página."),
    ("--panda-cover-rgb", "Fondo de las pantallas de portada."),
    ("--panda-strong-rgb", "Fondo de resaltes fuertes (RGB)."),
    ("--panda-replay-rgb", "Fondo de la pantalla de replay."),
    ("--panda-loader-rgb", "Fondo del indicador de carga."),
    ("--panda-input", "Fondo de los campos de texto."),
    ("--panda-input-soft", "Fondo de los campos secundarios."),
    ("--panda-chip", "Fondo de etiquetas/chips (roles)."),
    ("--panda-green-a", "Botones verdes · tono claro."),
    ("--panda-green-b", "Botones verdes · tono oscuro."),
    ("--panda-red-a", "Botones rojos · tono claro."),
    ("--panda-red-b", "Botones rojos · tono oscuro."),
    ("--panda-gold", "Dorado para puntos, monedas y destacados."),
    ("--panda-head-a", "Barra de arriba (header) · tono claro."),
    ("--panda-head-b", "Barra de arriba · tono medio."),
    ("--panda-head-c", "Barra de arriba · tono oscuro."),
    ("--panda-music-a", "Reproductor de música · fondo."),
    ("--panda-music-b", "Reproductor de música · tono oscuro."),
    (
        "--panda-music-h-a",
        "Reproductor al pasar el mouse · tono claro.",
    ),
    (
        "--panda-music-h-b",
        "Reproductor al pasar el mouse · tono oscuro.",
    ),
];

pub const VAR_GROUPS: &[(&str, &[&str])] = &[
    (
        "Acento y foco",
        &["--panda-accent", "--panda-accent-bright", "--panda-focus"],
    ),
    (
        "Botones",
        &[
            "--panda-btn-a",
            "--panda-btn-b",
            "--panda-btn-hover-a",
            "--panda-btn-hover-b",
            "--panda-ok-b",
        ],
    ),
    (
        "Texto",
        &[
            "--panda-text",
            "--panda-text-head",
            "--panda-text-soft",
            "--panda-text-dim",
            "--panda-text-mid",
            "--panda-text-muted",
        ],
    ),
    (
        "Paneles",
        &[
            "--panda-panel-a",
            "--panda-panel-b",
            "--panda-panel2-a",
            "--panda-panel2-b",
            "--panda-panel3-a",
            "--panda-panel3-mid",
            "--panda-panel3-b",
            "--panda-panel4-a",
            "--panda-panel4-b",
            "--panda-panel5-a",
            "--panda-panel5-b",
        ],
    ),
    (
        "Fondos",
        &[
            "--panda-body-a",
            "--panda-body-b",
            "--panda-body-c",
            "--panda-cover-rgb",
            "--panda-strong-rgb",
            "--panda-replay-rgb",
            "--panda-loader-rgb",
            "--panda-input",
            "--panda-input-soft",
            "--panda-chip",
            "--panda-green-a",
            "--panda-green-b",
            "--panda-red-a",
            "--panda-red-b",
            "--panda-gold",
        ],
    ),
    (
        "Header y música",
        &[
            "--panda-head-a",
            "--panda-head-b",
            "--panda-head-c",
            "--panda-music-a",
            "--panda-music-b",
            "--panda-music-h-a",
            "--panda-music-h-b",
        ],
    ),
];

fn lookup(table: &[(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, value)| *value)
}

pub fn var_label(key: &str) -> String {
    lookup(VAR_LABELS, key)
        .map(str::to_string)
        .unwrap_or_else(|| key.to_string())
}

pub fn editor_label(key: &str) -> String {
    if let Some(value) = lookup(EDITOR_LABELS, key) {
        return value.to_string();
    }
    let stripped = key.strip_prefix("--panda-").unwrap_or(key);
    let mut out = String::with_capacity(stripped.len());
    let mut dashes = false;
    for ch in stripped.chars() {
        if ch == '-' {
            dashes = true;
            continue;
        }
        if dashes && ch.is_ascii_lowercase() {
            out.push(' ');
            out.push(ch.to_ascii_uppercase());
            dashes = false;
        } else {
            if dashes {
                out.push('-');
                dashes = false;
            }
            out.push(ch);
        }
    }
    out
}

pub fn var_hint(key: &str) -> String {
    if let Some(base) = key.strip_suffix("-rgb") {
        let hint = lookup(VAR_HINTS, base).unwrap_or("");
        let hint = hint.strip_suffix('.').unwrap_or(hint);
        if hint.is_empty() {
            "· versión RGB (para transparencias).".to_string()
        } else {

            format!("{hint} · versión RGB (para transparencias).")
        }
    } else {
        lookup(VAR_HINTS, key).unwrap_or("").to_string()
    }
}

