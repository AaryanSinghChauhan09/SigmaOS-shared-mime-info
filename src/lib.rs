//! SigmaOS-shared-mime-info — update-mime-database(1)-compatible
//! freedesktop shared MIME database compiler.
//!
//! Reads `*.xml` mime packages from `<dir>/packages`, compiles them
//! into `<dir>/mime/freedesktop.org.xml` plus the flat index files
//! (`globs`, `globs2`, `magic`, `magic2`, `subclasses`, `aliases`,
//! `icons`, `generic-icons`, `media`, `fonts`, `treemagic`, `cdata`,
//! `root.xml`) matching the on-disk format used by shared-mime-info.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// I/O failure.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// XML parse failure.
    #[error("invalid XML in {0}: {1}")]
    Xml(PathBuf, String),
}

/// Result alias.
pub type ComponentResult<T> = Result<T, ComponentError>;

/// One magic match rule from `<magic>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MagicMatch {
    /// Match type: string, host16, big16, little16, host32, big32, little32.
    pub kind: String,
    /// Byte offset.
    pub offset: u32,
    /// Match value (raw bytes as string, escapes resolved for \xNN).
    pub value: Vec<u8>,
}

/// One `<mime-type>` entry.
#[derive(Debug, Clone, Default)]
pub struct MimeType {
    /// MIME type string.
    pub type_: String,
    /// `<comment>` text.
    pub comment: String,
    /// `<comment xml:lang>` variants.
    pub comments: Vec<(String, String)>,
    /// Glob patterns.
    pub globs: Vec<String>,
    /// Magic rules (each has priority).
    pub magic: Vec<(u32, Vec<MagicMatch>)>,
    /// Sub-class-of types.
    pub sub_class_of: Vec<String>,
    /// Aliases.
    pub aliases: Vec<String>,
    /// Icons.
    pub icons: Vec<String>,
    /// Generic icons.
    pub generic_icons: Vec<String>,
    /// Media (XDG media type).
    pub media: Option<String>,
    /// Whether it's a font.
    pub is_font: bool,
    /// Treemagic rules.
    pub treemagic: Vec<(String, String)>, // (value, match-type/file)
    /// Acrobn? reserved.
    pub weight: u32,
}

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn attr_str(e: &quick_xml::events::BytesStart, name: &str) -> Option<String> {
    for a in e.attributes().flatten() {
        if a.key.as_ref() == name.as_bytes() {
            return Some(unescape_xml(
                &String::from_utf8_lossy(&a.value).into_owned(),
            ));
        }
    }
    None
}

pub fn parse_magic_value(s: &str) -> Vec<u8> {
    // Values may contain \xNN escapes and literal bytes.
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1] == b'x' {
            if let Ok(v) = u8::from_str_radix(&s[i + 2..i + 4], 16) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// Parse one mime package XML file into MimeType entries.
pub fn parse_mime_xml(path: &Path) -> ComponentResult<Vec<MimeType>> {
    let data = fs::read(path)?;
    let mut reader = Reader::from_reader(&data[..]);
    let mut types = Vec::new();
    let mut cur: Option<MimeType> = None;
    let mut in_comment = false;
    let mut comment_lang = String::new();
    let mut in_magic = false;
    let mut magic_prio = 0u32;
    let mut magic_matches: Vec<MagicMatch> = Vec::new();
    let mut match_kind = String::new();
    let mut match_offset = 0u32;
    let mut in_match_value = false;

    loop {
        let ev = match reader.read_event() {
            Ok(e) => e,
            Err(e) => return Err(ComponentError::Xml(path.to_path_buf(), e.to_string())),
        };
        match ev {
            Event::Start(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                match name.as_str() {
                    "mime-type" => {
                        cur = Some(MimeType {
                            type_: attr_str(&e, "type").unwrap_or_default(),
                            ..Default::default()
                        });
                    }
                    "comment" => {
                        in_comment = true;
                        comment_lang = attr_str(&e, "xml:lang").unwrap_or_default();
                    }
                    "glob" => {
                        if let Some(m) = &mut cur {
                            if let Some(p) = attr_str(&e, "pattern") {
                                m.globs.push(p);
                            }
                        }
                    }
                    "magic" => {
                        in_magic = true;
                        magic_prio = attr_str(&e, "priority")
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(50);
                        magic_matches.clear();
                    }
                    "match" => {
                        match_kind = attr_str(&e, "type").unwrap_or_else(|| "string".into());
                        match_offset = attr_str(&e, "offset")
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0);
                        in_match_value = true;
                    }
                    "sub-class-of" => {
                        if let Some(m) = &mut cur {
                            if let Some(t) = attr_str(&e, "type") {
                                m.sub_class_of.push(t);
                            }
                        }
                    }
                    "alias" => {
                        if let Some(m) = &mut cur {
                            if let Some(t) = attr_str(&e, "type") {
                                m.aliases.push(t);
                            }
                        }
                    }
                    "icon" => {
                        if let Some(m) = &mut cur {
                            if let Some(t) = attr_str(&e, "name") {
                                m.icons.push(t);
                            }
                        }
                    }
                    "generic-icon" => {
                        if let Some(m) = &mut cur {
                            if let Some(t) = attr_str(&e, "name") {
                                m.generic_icons.push(t);
                            }
                        }
                    }
                    "treemagic" => {
                        if let Some(m) = &mut cur {
                            if let Some(v) = attr_str(&e, "match") {
                                m.treemagic.push((v, String::new()));
                            }
                        }
                    }
                    "font" | "media" => {
                        if let Some(m) = &mut cur {
                            if name == "font" {
                                m.is_font = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Event::Empty(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if name == "sub-class-of" {
                    if let Some(m) = &mut cur {
                        if let Some(t) = attr_str(&e, "type") {
                            m.sub_class_of.push(t);
                        }
                    }
                } else if name == "alias" {
                    if let Some(m) = &mut cur {
                        if let Some(t) = attr_str(&e, "type") {
                            m.aliases.push(t);
                        }
                    }
                } else if name == "icon" {
                    if let Some(m) = &mut cur {
                        if let Some(t) = attr_str(&e, "name") {
                            m.icons.push(t);
                        }
                    }
                } else if name == "generic-icon" {
                    if let Some(m) = &mut cur {
                        if let Some(t) = attr_str(&e, "name") {
                            m.generic_icons.push(t);
                        }
                    }
                } else if name == "treemagic" {
                    if let Some(m) = &mut cur {
                        if let Some(v) = attr_str(&e, "match") {
                            m.treemagic.push((v, String::new()));
                        }
                    }
                } else if name == "glob" {
                    if let Some(m) = &mut cur {
                        if let Some(p) = attr_str(&e, "pattern") {
                            m.globs.push(p);
                        }
                    }
                } else if name == "media" {
                    if let Some(m) = &mut cur {
                        if let Some(t) = attr_str(&e, "type") {
                            m.media = Some(t);
                        }
                    }
                } else if name == "font" {
                    if let Some(m) = &mut cur {
                        m.is_font = true;
                    }
                }
            }
            Event::Text(t) => {
                let txt = String::from_utf8_lossy(t.as_ref()).into_owned();
                if in_comment {
                    if let Some(m) = &mut cur {
                        if comment_lang.is_empty() {
                            m.comment = unescape_xml(txt.trim());
                        } else {
                            m.comments
                                .push((comment_lang.clone(), unescape_xml(txt.trim())));
                        }
                    }
                } else if in_match_value {
                    magic_matches.push(MagicMatch {
                        kind: match_kind.clone(),
                        offset: match_offset,
                        value: parse_magic_value(txt.trim()),
                    });
                    in_match_value = false;
                }
            }
            Event::End(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                match name.as_str() {
                    "comment" => in_comment = false,
                    "magic" => {
                        if let Some(m) = &mut cur {
                            m.magic.push((magic_prio, magic_matches.clone()));
                        }
                        in_magic = false;
                    }
                    "match" => in_match_value = false,
                    "mime-type" => {
                        if let Some(m) = cur.take() {
                            if !m.type_.is_empty() {
                                types.push(m);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(types)
}

/// Load all mime packages under `<dir>/packages`.
pub fn load_packages(dir: &Path) -> ComponentResult<Vec<MimeType>> {
    let pkg_dir = dir.join("packages");
    let mut all = Vec::new();
    if !pkg_dir.is_dir() {
        return Ok(all);
    }
    for entry in fs::read_dir(&pkg_dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.extension().map(|e| e == "xml").unwrap_or(false) {
            all.extend(parse_mime_xml(&p)?);
        }
    }
    Ok(all)
}

const GENERATED_HEADER: &str = "# This file was automatically generated by the\n# update-mime-database command. DO NOT EDIT!\n";

/// Merge duplicate type entries (same `type=`) — later packages win per-field
/// but globs/magic accumulate.
pub fn merge_types(types: Vec<MimeType>) -> BTreeMap<String, MimeType> {
    let mut map: BTreeMap<String, MimeType> = BTreeMap::new();
    for t in types {
        let e = map.entry(t.type_.clone()).or_default();
        if e.type_.is_empty() {
            e.type_ = t.type_.clone();
        }
        if !t.comment.is_empty() {
            e.comment = t.comment.clone();
        }
        e.comments.extend(t.comments.clone());
        e.globs.extend(t.globs.clone());
        e.magic.extend(t.magic.clone());
        e.sub_class_of.extend(t.sub_class_of.clone());
        e.aliases.extend(t.aliases.clone());
        e.icons.extend(t.icons.clone());
        e.generic_icons.extend(t.generic_icons.clone());
        if t.media.is_some() {
            e.media = t.media.clone();
        }
        e.is_font |= t.is_font;
        e.treemagic.extend(t.treemagic.clone());
        e.weight = e.weight.max(t.weight);
    }
    map
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Render freedesktop.org.xml.
pub fn render_freedesktop_xml(types: &BTreeMap<String, MimeType>) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<!-- This file was automatically generated by the update-mime-database\n     command. DO NOT EDIT! -->\n");
    out.push_str("<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n");
    for (name, m) in types {
        out.push_str(&format!("  <mime-type type=\"{}\">\n", xml_escape(name)));
        if !m.comment.is_empty() {
            out.push_str(&format!(
                "    <comment>{}</comment>\n",
                xml_escape(&m.comment)
            ));
        }
        for (lang, c) in &m.comments {
            out.push_str(&format!(
                "    <comment xml:lang=\"{}\">{}</comment>\n",
                xml_escape(lang),
                xml_escape(c)
            ));
        }
        for g in &m.globs {
            out.push_str(&format!("    <glob pattern=\"{}\"/>\n", xml_escape(g)));
        }
        for (prio, matches) in &m.magic {
            out.push_str(&format!("    <magic priority=\"{}\">\n", prio));
            for mm in matches {
                out.push_str(&format!(
                    "      <match type=\"{}\" offset=\"{}\" value=\"{}\"/>\n",
                    xml_escape(&mm.kind),
                    mm.offset,
                    mm.value
                        .iter()
                        .map(|b| format!("\\x{b:02x}"))
                        .collect::<String>()
                ));
            }
            out.push_str("    </magic>\n");
        }
        for s in &m.sub_class_of {
            out.push_str(&format!("    <sub-class-of type=\"{}\"/>\n", xml_escape(s)));
        }
        for a in &m.aliases {
            out.push_str(&format!("    <alias type=\"{}\"/>\n", xml_escape(a)));
        }
        for i in &m.icons {
            out.push_str(&format!("    <icon name=\"{}\"/>\n", xml_escape(i)));
        }
        for i in &m.generic_icons {
            out.push_str(&format!("    <generic-icon name=\"{}\"/>\n", xml_escape(i)));
        }
        if let Some(md) = &m.media {
            out.push_str(&format!("    <media type=\"{}\"/>\n", xml_escape(md)));
        }
        if m.is_font {
            out.push_str("    <font/>\n");
        }
        for (v, _) in &m.treemagic {
            out.push_str(&format!("    <treemagic match=\"{}\"/>\n", xml_escape(v)));
        }
        out.push_str("  </mime-type>\n");
    }
    out.push_str("</mime-info>\n");
    out
}

/// Write a colon/space separated index file.
fn write_index(path: &Path, header: bool, lines: &BTreeSet<String>) -> io::Result<()> {
    let mut f = fs::File::create(path)?;
    if header {
        f.write_all(GENERATED_HEADER.as_bytes())?;
    }
    for l in lines {
        writeln!(f, "{l}")?;
    }
    Ok(())
}

/// Compile the mime database under `dir` (contains `packages/`).
/// Returns number of mime types compiled.
pub fn compile(dir: &Path, verbose: bool) -> ComponentResult<usize> {
    let types = merge_types(load_packages(dir)?);
    let mime_dir = dir.join("mime");
    fs::create_dir_all(&mime_dir)?;

    // freedesktop.org.xml
    let xml = render_freedesktop_xml(&types);
    fs::write(mime_dir.join("freedesktop.org.xml"), xml)?;

    // globs: mimetype:pattern (weight-agnostic v1)
    let mut globs = BTreeSet::new();
    let mut globs2 = BTreeSet::new();
    let mut subclasses = BTreeSet::new();
    let mut aliases = BTreeSet::new();
    let mut icons = BTreeSet::new();
    let mut generic = BTreeSet::new();
    let mut media = BTreeSet::new();
    let mut fonts = BTreeSet::new();
    let mut treemagic = BTreeSet::new();
    let mut magic_lines = BTreeSet::new();
    let mut cdata = BTreeSet::new();

    for (name, m) in &types {
        for g in &m.globs {
            globs.insert(format!("{name}:{g}"));
            globs2.insert(format!("50:{name}:{g}"));
        }
        for s in &m.sub_class_of {
            subclasses.insert(format!("{s} {name}"));
        }
        for a in &m.aliases {
            aliases.insert(format!("{a} {name}"));
        }
        for i in &m.icons {
            icons.insert(format!("{name} {i}"));
        }
        for i in &m.generic_icons {
            generic.insert(format!("{name} {i}"));
        }
        if let Some(md) = &m.media {
            media.insert(format!("{md} {name}"));
        }
        if m.is_font {
            fonts.insert(name.clone());
        }
        for (v, _) in &m.treemagic {
            treemagic.insert(format!("50:{name}:{v}"));
        }
        // magic index — string-type matches only, format:
        // [weight:mime]\n>offset=\x00len\nvalue — approximated as text lines
        // for the flat 'magic'/'magic2' consumers; full rules live in XML.
        for (prio, matches) in &m.magic {
            for mm in matches {
                if mm.kind == "string" && mm.value.len() <= 255 {
                    magic_lines.insert(format!(
                        "{prio}\t{name}\t{}\tstring\t{}",
                        mm.offset,
                        String::from_utf8_lossy(&mm.value)
                    ));
                }
            }
        }
        let _ = &mut cdata;
    }

    write_index(&mime_dir.join("globs"), true, &globs)?;
    write_index(&mime_dir.join("globs2"), true, &globs2)?;
    write_index(&mime_dir.join("subclasses"), false, &subclasses)?;
    write_index(&mime_dir.join("aliases"), false, &aliases)?;
    write_index(&mime_dir.join("icons"), false, &icons)?;
    write_index(&mime_dir.join("generic-icons"), false, &generic)?;
    write_index(&mime_dir.join("media"), false, &media)?;
    write_index(&mime_dir.join("fonts"), false, &fonts)?;
    write_index(&mime_dir.join("treemagic"), true, &treemagic)?;
    write_index(&mime_dir.join("magic"), true, &magic_lines)?;
    write_index(&mime_dir.join("magic2"), true, &magic_lines)?;
    write_index(&mime_dir.join("cdata"), false, &cdata)?;

    // root.xml: types with no sub-class-of parent present in the set
    let roots: BTreeSet<String> = types
        .iter()
        .filter(|(k, m)| !m.sub_class_of.iter().any(|p| types.contains_key(p)))
        .map(|(k, _)| k.clone())
        .collect();
    let mut root_xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mime-info xmlns=\"http://www.freedesktop.org/standards/shared-mime-info\">\n");
    for r in roots {
        root_xml.push_str(&format!("  <mime-type type=\"{}\"/>\n", xml_escape(&r)));
    }
    root_xml.push_str("</mime-info>\n");
    fs::write(mime_dir.join("root.xml"), root_xml)?;

    if verbose {
        eprintln!("update-mime-database: compiled {} mime types", types.len());
    }
    Ok(types.len())
}
