//! Pure-Rust gettext `.po` i18n runtime reusing upstream Rnote (`flxzt/rnote`, GPL-3.0-or-later)
//! community translation catalogs across all platforms (Desktop, iPadOS, and Android).

use std::collections::HashMap;
use std::sync::Arc;

/// Bundled upstream Rnote translation catalogs (`(code, display_name, po_source)`).
pub const BUNDLED_LOCALES: &[(&str, &str, &str)] = &[
    ("en", "English", ""),
    ("es", "Español", include_str!("../assets/po/es.po")),
    ("de", "Deutsch", include_str!("../assets/po/de.po")),
    ("fr", "Français", include_str!("../assets/po/fr.po")),
    (
        "pt_BR",
        "Português (BR)",
        include_str!("../assets/po/pt_BR.po"),
    ),
    ("pt", "Português", include_str!("../assets/po/pt.po")),
    ("it", "Italiano", include_str!("../assets/po/it.po")),
    ("nl", "Nederlands", include_str!("../assets/po/nl.po")),
    ("pl", "Polski", include_str!("../assets/po/pl.po")),
    ("ru", "Русский", include_str!("../assets/po/ru.po")),
    ("uk", "Українська", include_str!("../assets/po/uk.po")),
    ("ja", "日本語", include_str!("../assets/po/ja.po")),
    ("ko", "한국어", include_str!("../assets/po/ko.po")),
    (
        "zh_Hans",
        "中文 (简体)",
        include_str!("../assets/po/zh_Hans.po"),
    ),
    (
        "zh_Hant",
        "中文 (繁體)",
        include_str!("../assets/po/zh_Hant.po"),
    ),
    ("tr", "Türkçe", include_str!("../assets/po/tr.po")),
    ("sv", "Svenska", include_str!("../assets/po/sv.po")),
    ("fi", "Suomi", include_str!("../assets/po/fi.po")),
    ("cs", "Čeština", include_str!("../assets/po/cs.po")),
    ("hu", "Magyar", include_str!("../assets/po/hu.po")),
    ("ro", "Română", include_str!("../assets/po/ro.po")),
    (
        "nb_NO",
        "Norsk Bokmål",
        include_str!("../assets/po/nb_NO.po"),
    ),
    ("id", "Bahasa Indonesia", include_str!("../assets/po/id.po")),
    ("vi", "Tiếng Việt", include_str!("../assets/po/vi.po")),
    ("ca_eu", "Euskara", include_str!("../assets/po/eu.po")),
    ("et", "Eesti", include_str!("../assets/po/et.po")),
    ("bs", "Bosanski", include_str!("../assets/po/bs.po")),
    ("sl", "Slovenščina", include_str!("../assets/po/sl.po")),
    ("eo", "Esperanto", include_str!("../assets/po/eo.po")),
    ("ar", "العربية", include_str!("../assets/po/ar.po")),
    ("fa", "فارسی", include_str!("../assets/po/fa.po")),
    ("he", "עברית", include_str!("../assets/po/he.po")),
    ("hi", "हिन्दी", include_str!("../assets/po/hi.po")),
    ("bn", "বাংলা", include_str!("../assets/po/bn.po")),
    ("ta", "தமிழ்", include_str!("../assets/po/ta.po")),
    ("th", "ไทย", include_str!("../assets/po/th.po")),
];

/// Translation catalog state for `rnote-egui`.
#[derive(Debug, Clone)]
pub struct I18n {
    locale: String,
    catalog: Arc<HashMap<String, String>>,
}

impl Default for I18n {
    fn default() -> Self {
        Self::english()
    }
}

impl I18n {
    /// Creates an English (`"en"`) translation context (zero `.po` parsing overhead).
    #[must_use]
    pub fn english() -> Self {
        Self {
            locale: "en".to_owned(),
            catalog: Arc::new(HashMap::new()),
        }
    }

    /// Creates a translation context initialized from the host's `LC_ALL` / `LC_MESSAGES` / `LANG`.
    #[must_use]
    pub fn from_system_locale() -> Self {
        let detected = detect_system_locale();
        Self::from_locale(&detected)
    }

    /// Loads a bundled locale code (`"en"`, `"es"`, `"de"`, `"pt_BR"`, `"fr"`, etc.).
    /// Unrecognized codes fall back cleanly to `"en"`.
    #[must_use]
    pub fn from_locale(code: &str) -> Self {
        let resolved = resolve_locale_code(code);
        if resolved == "en" {
            return Self::english();
        }
        if let Some((_, _, po_src)) = BUNDLED_LOCALES.iter().find(|(c, _, _)| *c == resolved) {
            Self {
                locale: resolved.to_owned(),
                catalog: Arc::new(parse_po_catalog(po_src)),
            }
        } else {
            Self::english()
        }
    }

    /// Returns the active locale code (e.g. `"en"`, `"es"`, `"pt_BR"`).
    #[must_use]
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Returns the human-readable native display name of the active locale.
    #[must_use]
    pub fn locale_display_name(&self) -> &str {
        BUNDLED_LOCALES
            .iter()
            .find(|(c, _, _)| *c == self.locale)
            .map_or("English", |(_, name, _)| *name)
    }

    /// Number of loaded non-empty translations in the active catalog.
    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.catalog.len()
    }

    /// Translates `msgid` using the active catalog, supplementary fallback, or English source.
    #[must_use]
    pub fn tr<'a>(&'a self, msgid: &'a str) -> &'a str {
        if self.locale == "es" && msgid == "Show Origin Indicator" {
            return "Indicador de origen";
        }
        if let Some(translated) = self.catalog.get(msgid)
            && !translated.is_empty()
        {
            return translated.as_str();
        }
        if let Some(extra) = supplementary_tr(&self.locale, msgid) {
            return extra;
        }
        if let Some(clean) = msgid.strip_prefix('_') {
            return clean;
        }
        msgid
    }
}

fn supplementary_tr(locale: &str, msgid: &str) -> Option<&'static str> {
    match locale {
        "es" => match msgid {
            "Language" => Some("Idioma"),
            "Open Folder…" => Some("Abrir carpeta…"),
            "Refresh" => Some("Actualizar"),
            "Workspace Directory" => Some("Carpeta de trabajo"),
            "Notebooks & PDFs" => Some("Cuadernos y PDFs"),
            "Show Page Borders" => Some("Mostrar los Bordes del Formato"),
            "Right-handed Tools" => Some("Barra a la derecha"),
            "Origin (0,0)" => Some("Origen (0,0)"),
            "Clear Doc" => Some("Limpiar doc."),
            "Clear Document" => Some("Limpiar documento"),
            "New Tab" => Some("Pestaña nueva"),
            "Save Document" => Some("Guardar documento"),
            "Save As…" => Some("Guardar como…"),
            "Open Document…" => Some("Abrir documento…"),
            "Import PDF…" => Some("Importar PDF…"),
            "PDF Textbook" => Some("Libro PDF"),
            "Button Shortcuts" => Some("Atajos de botones"),
            "Secondary Button" => Some("Botón secundario"),
            "Move" => Some("Mover"),
            "Invert Colors" => Some("Invertir colores"),
            "Workspace & Input" => Some("Área y entrada"),
            "Grid Spacing" => Some("Espaciado"),
            "Zoom & Navigation" => Some("Zoom y navegación"),
            "Application" => Some("Aplicación"),
            "Format Border Color" => Some("Color del borde"),
            "Background Color" => Some("Color de fondo"),
            "Pattern Color" => Some("Color del patrón"),
            "Pattern Spacing" => Some("Espaciado del patrón"),
            "Reset Format" => Some("Restablecer formato"),
            "Canvas Actions" => Some("Acciones del lienzo"),
            "Stroke Color Target" => Some("Color de trazo"),
            "Fill Color Target" => Some("Color de relleno"),
            "Custom Color Picker" => Some("Selector de color personalizado"),
            "Line" => Some("Línea"),
            "Rectangle" => Some("Rectángulo"),
            "Ellipse" => Some("Elipse"),
            "Arrow" => Some("Flecha"),
            "2D Coordinate System" => Some("Sistema de coordenadas 2D"),
            "1st Quadrant Coordinate System" => Some("Sistema de coordenadas (1.er cuadrante)"),
            "3D Coordinate System" => Some("Sistema de coordenadas 3D"),
            "Shape Grid" => Some("Cuadrícula de tabla"),
            "Select With a Polygon" => Some("Seleccionar con un polígono"),
            "Select With a Rectangle" => Some("Seleccionar con un rectángulo"),
            "Select One by One" => Some("Seleccionar uno por uno"),
            "Select Intersecting Path" => Some("Seleccionar trazo secante"),
            "Lock Aspect Ratio" => Some("Bloquear relación de aspecto"),
            "Select All" => Some("Seleccionar todo"),
            "Deselect All" => Some("Deseleccionar todo"),
            "Invert Selection Colors" => Some("Invertir colores de selección"),
            "Duplicate Selection" => Some("Duplicar selección"),
            "Delete Selection" => Some("Eliminar selección"),
            "No folder selected" => Some("Ninguna carpeta seleccionada"),
            "No .inkbook, .rnote, or .pdf files found in this folder." => {
                Some("No se encontraron archivos .inkbook, .rnote o .pdf en esta carpeta.")
            }
            _ => None,
        },
        "de" => match msgid {
            "Language" => Some("Sprache"),
            "Open Folder…" => Some("Ordner öffnen…"),
            "Refresh" => Some("Aktualisieren"),
            "Workspace Directory" => Some("Arbeitsverzeichnis"),
            "Notebooks & PDFs" => Some("Notizbücher & PDFs"),
            "New Tab" => Some("Neuer Tab"),
            "Invert Colors" => Some("Farben umkehren"),
            "Button Shortcuts" => Some("Tastenkurzbefehle"),
            "Secondary Button" => Some("Sekundäre Taste"),
            "Move" => Some("Verschieben"),
            _ => None,
        },
        "fr" => match msgid {
            "Language" => Some("Langue"),
            "Open Folder…" => Some("Ouvrir un dossier…"),
            "Refresh" => Some("Actualiser"),
            "Workspace Directory" => Some("Répertoire de travail"),
            "Notebooks & PDFs" => Some("Cahiers et PDF"),
            "New Tab" => Some("Nouvel onglet"),
            "Invert Colors" => Some("Inverser les couleurs"),
            "Button Shortcuts" => Some("Raccourcis de boutons"),
            "Secondary Button" => Some("Bouton secondaire"),
            "Move" => Some("Déplacer"),
            _ => None,
        },
        "pt_BR" | "pt" => match msgid {
            "Language" => Some("Idioma"),
            "Open Folder…" => Some("Abrir pasta…"),
            "Refresh" => Some("Atualizar"),
            "Workspace Directory" => Some("Pasta de trabalho"),
            "Notebooks & PDFs" => Some("Cadernos e PDFs"),
            "New Tab" => Some("Nova aba"),
            "Invert Colors" => Some("Inverter cores"),
            "Button Shortcuts" => Some("Atalhos de botões"),
            "Secondary Button" => Some("Botão secundário"),
            "Move" => Some("Mover"),
            _ => None,
        },
        _ => None,
    }
}

/// Normalizes a POSIX locale string (e.g. `"es_AR.UTF-8"`, `"zh_CN"`) to a bundled locale key.
#[must_use]
pub fn resolve_locale_code(raw: &str) -> &'static str {
    let trimmed = raw
        .split(['.', '@'])
        .next()
        .unwrap_or("")
        .trim()
        .replace('-', "_");
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("C") || trimmed == "POSIX" {
        return "en";
    }
    if let Some((code, _, _)) = BUNDLED_LOCALES
        .iter()
        .find(|(c, _, _)| c.eq_ignore_ascii_case(&trimmed))
    {
        return code;
    }
    match trimmed.as_str() {
        "zh_CN" | "zh_SG" => return "zh_Hans",
        "zh_TW" | "zh_HK" => return "zh_Hant",
        "eu" => return "ca_eu",
        _ => {}
    }
    if let Some((base, _)) = trimmed.split_once('_')
        && let Some((code, _, _)) = BUNDLED_LOCALES
            .iter()
            .find(|(c, _, _)| c.eq_ignore_ascii_case(base))
    {
        return code;
    }
    "en"
}

/// Detects the preferred locale from standard POSIX environment variables (`LC_ALL`, `LC_MESSAGES`, `LANG`).
#[must_use]
pub fn detect_system_locale() -> String {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var)
            && !val.trim().is_empty()
        {
            return resolve_locale_code(&val).to_owned();
        }
    }
    "en".to_owned()
}

/// Parses a UTF-8 gettext `.po` file into `(msgid -> msgstr)` with GTK `_` mnemonics stripped.
#[must_use]
pub fn parse_po_catalog(src: &str) -> HashMap<String, String> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Field {
        None,
        Context,
        Id,
        Str,
    }

    let mut map = HashMap::new();
    let mut cur_id = String::new();
    let mut cur_str = String::new();
    let mut has_ctx = false;
    let mut field = Field::None;

    let flush =
        |id: &mut String, s: &mut String, ctx: &mut bool, out: &mut HashMap<String, String>| {
            if !id.is_empty() && !s.is_empty() && !*ctx {
                let clean = strip_gtk_mnemonic(s);
                out.entry(id.clone()).or_insert(clean);
            }
            id.clear();
            s.clear();
            *ctx = false;
        };

    for raw_line in src.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            if line.is_empty() {
                flush(&mut cur_id, &mut cur_str, &mut has_ctx, &mut map);
                field = Field::None;
            }
            continue;
        }
        if line.starts_with("msgctxt ") {
            has_ctx = true;
            field = Field::Context;
        } else if let Some(rest) = line.strip_prefix("msgid ") {
            flush(&mut cur_id, &mut cur_str, &mut has_ctx, &mut map);
            field = Field::Id;
            if let Some(decoded) = parse_po_quoted(rest) {
                cur_id.push_str(&decoded);
            }
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            field = Field::Str;
            if let Some(decoded) = parse_po_quoted(rest) {
                cur_str.push_str(&decoded);
            }
        } else if line.starts_with('"')
            && let Some(decoded) = parse_po_quoted(line)
        {
            match field {
                Field::Id => cur_id.push_str(&decoded),
                Field::Str => cur_str.push_str(&decoded),
                Field::Context | Field::None => {}
            }
        }
    }
    flush(&mut cur_id, &mut cur_str, &mut has_ctx, &mut map);
    map
}

fn parse_po_quoted(s: &str) -> Option<String> {
    let trimmed = s.trim();
    let inner = trimmed.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => break,
            }
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn strip_gtk_mnemonic(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '_' {
            if let Some(&next) = chars.peek()
                && next == '_'
            {
                out.push('_');
                let _ = chars.next();
            }
            // Otherwise skip single GTK mnemonic underscore.
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_po_catalogs_translate_key_ui_terms() {
        let es = I18n::from_locale("es");
        assert_eq!(es.locale(), "es");
        assert!(es.entry_count() > 100);
        assert_eq!(es.tr("Workspace"), "Área de trabajo");
        assert_eq!(es.tr("Settings"), "Configuración");
        assert_eq!(es.tr("Page Format"), "Formato de la página");
        assert_eq!(es.tr("Semi Infinite"), "Semiinfinito");
        assert_eq!(es.tr("Grid"), "Cuadrícula");
        assert_eq!(
            es.tr("Return to Origin Page"),
            "Volver a la página de origen"
        );
        assert_eq!(
            es.tr("Draw With _Touch Input"),
            "Dibujar con entrada táctil"
        );

        let de = I18n::from_locale("de");
        assert_eq!(de.locale(), "de");
        assert_ne!(de.tr("Settings"), "Settings");

        let fr = I18n::from_locale("fr");
        assert_eq!(fr.locale(), "fr");
        assert_ne!(fr.tr("Settings"), "Settings");

        let en = I18n::from_locale("en");
        assert_eq!(en.tr("Settings"), "Settings");
    }

    #[test]
    fn locale_resolution_handles_posix_variants() {
        assert_eq!(resolve_locale_code("es_AR.UTF-8"), "es");
        assert_eq!(resolve_locale_code("pt_BR.UTF-8"), "pt_BR");
        assert_eq!(resolve_locale_code("zh_CN.UTF-8"), "zh_Hans");
        assert_eq!(resolve_locale_code("C.UTF-8"), "en");
    }
}
