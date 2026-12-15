use sigmaos_shared_mime_info::*;
use std::fs;

const PKG: &str = r#"<?xml version="1.0"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="text/x-test">
    <comment>Test type</comment>
    <comment xml:lang="de">Testtyp</comment>
    <glob pattern="*.tst"/>
    <magic priority="50">
      <match type="string" offset="0">TST!</match>
    </magic>
    <sub-class-of type="text/plain"/>
    <alias type="text/x-old-test"/>
    <icon name="text-x-test"/>
    <generic-icon name="text"/>
    <media type="text"/>
  </mime-type>
  <mime-type type="application/x-bin-test">
    <comment>Binary test</comment>
    <glob pattern="*.bt"/>
    <sub-class-of type="text/x-test"/>
  </mime-type>
</mime-info>"#;

fn fixture() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mime{}", std::process::id()));
    let pkg = dir.join("packages");
    fs::create_dir_all(&pkg).unwrap();
    fs::write(pkg.join("test.xml"), PKG).unwrap();
    dir
}

#[test]
fn parses_mime_xml() {
    let dir = fixture();
    let types = parse_mime_xml(&dir.join("packages/test.xml")).unwrap();
    assert_eq!(types.len(), 2);
    let t = &types[0];
    assert_eq!(t.type_, "text/x-test");
    assert_eq!(t.comment, "Test type");
    assert!(t.comments.iter().any(|(l, c)| l == "de" && c == "Testtyp"));
    assert_eq!(t.globs, vec!["*.tst"]);
    assert_eq!(t.magic[0].0, 50);
    assert_eq!(t.magic[0].1[0].value, b"TST!");
    assert_eq!(t.sub_class_of, vec!["text/plain"]);
    assert_eq!(t.aliases, vec!["text/x-old-test"]);
    assert_eq!(t.icons, vec!["text-x-test"]);
    assert_eq!(t.generic_icons, vec!["text"]);
    assert_eq!(t.media.as_deref(), Some("text"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compiles_database() {
    let dir = fixture();
    let n = compile(&dir, false).unwrap();
    assert_eq!(n, 2);
    let mime = dir.join("mime");
    let xml = fs::read_to_string(mime.join("freedesktop.org.xml")).unwrap();
    assert!(xml.contains("text/x-test"));
    assert!(xml.contains("<comment>Test type</comment>"));
    assert!(xml.contains("*.tst"));
    assert!(xml.contains("sub-class-of"));
    let globs = fs::read_to_string(mime.join("globs")).unwrap();
    assert!(globs.contains("text/x-test:*.tst"));
    let globs2 = fs::read_to_string(mime.join("globs2")).unwrap();
    assert!(globs2.contains("50:text/x-test:*.tst"));
    let subs = fs::read_to_string(mime.join("subclasses")).unwrap();
    assert!(subs.contains("text/plain text/x-test"));
    let aliases = fs::read_to_string(mime.join("aliases")).unwrap();
    assert!(aliases.contains("text/x-old-test text/x-test"));
    let root = fs::read_to_string(mime.join("root.xml")).unwrap();
    assert!(root.contains("text/x-test")); // parent text/plain absent → root
    assert!(!root.contains("application/x-bin-test")); // parent present → not root
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn merge_dedupes() {
    let types = vec![
        MimeType {
            type_: "a/b".into(),
            globs: vec!["*.x".into()],
            ..Default::default()
        },
        MimeType {
            type_: "a/b".into(),
            globs: vec!["*.y".into()],
            ..Default::default()
        },
    ];
    let m = merge_types(types);
    assert_eq!(m.len(), 1);
    assert_eq!(m["a/b"].globs.len(), 2);
}

#[test]
fn magic_value_escapes() {
    assert_eq!(parse_magic_value("TST!"), b"TST!");
    assert_eq!(parse_magic_value("\\x89PNG"), vec![0x89, b'P', b'N', b'G']);
}
