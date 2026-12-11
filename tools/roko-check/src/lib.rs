use ra_ap_rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
use serde::Deserialize;
use std::{collections::BTreeSet, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    #[serde(default)]
    pub godot: Option<GodotPolicy>,
    #[serde(default)]
    pub recovery_limits: Option<RecoveryPolicy>,
    #[serde(default)]
    pub export_limits: Option<ExportPolicy>,
    #[serde(default)]
    pub storage: Option<StoragePolicy>,
    pub max_source_lines: usize,
    pub max_test_lines: usize,
    pub packages: Vec<PackageRule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoragePolicy {
    pub max_tags: usize,
    pub max_tag_name_bytes: usize,
    pub project_version: u32,
    pub max_frames: usize,
    pub max_document_raster_bytes: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportPolicy {
    pub max_sheet_dimension: u32,
    pub max_sheet_bytes: usize,
    pub max_sheet_metadata_bytes: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryPolicy {
    pub max_files: usize,
    pub max_bytes: u64,
    pub interval_seconds: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GodotPolicy {
    pub path: String,
    pub status: String,
    pub tested_version: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageRule {
    pub name: String,
    pub path: String,
    pub status: String,
    pub internal: Vec<String>,
    pub external: Vec<String>,
}

#[derive(Deserialize)]
pub struct Metadata {
    pub packages: Vec<Package>,
}

#[derive(Deserialize)]
pub struct Package {
    pub name: String,
    pub manifest_path: String,
    pub dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
pub struct Dependency {
    pub name: String,
}

pub fn comment_lines(source: &str) -> Vec<usize> {
    let mut offset = 0;
    let mut line = 1;
    let mut comments = Vec::new();
    for token in tokenize(source, FrontmatterAllowed::No) {
        if matches!(
            token.kind,
            TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        ) {
            comments.push(line);
        }
        let end = offset + token.len as usize;
        line += source[offset..end]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count();
        offset = end;
    }
    comments
}

pub fn dependency_errors(rule: &PackageRule, dependencies: &[Dependency]) -> Vec<String> {
    dependencies
        .iter()
        .filter_map(|dependency| {
            let allowed = if dependency.name.starts_with("roko-") {
                &rule.internal
            } else {
                &rule.external
            };
            (!allowed.contains(&dependency.name)).then(|| {
                format!(
                    "{}: dependency {} is outside its declared boundary",
                    rule.name, dependency.name
                )
            })
        })
        .collect()
}

pub fn architecture_errors(root: &Path, policy: &Policy, metadata: &Metadata) -> Vec<String> {
    let mut errors = Vec::new();
    if let Some(godot) = &policy.godot {
        if godot.path != "tools/godot"
            || godot.status != "active"
            || godot.tested_version.is_empty()
        {
            errors.push("godot: invalid integration location/status/version".into());
        }
        for file in [
            "README.md",
            "addons/roko_importer/plugin.cfg",
            "addons/roko_importer/plugin.gd",
            "addons/roko_importer/importer.gd",
            "addons/roko_importer/validation.gd",
            "addons/roko_importer/frames.gd",
            "tests/run.py",
            "tests/verify.gd",
        ] {
            if !root.join(&godot.path).join(file).is_file() {
                errors.push(format!(
                    "godot: missing integration implementation/test {file}"
                ));
            }
        }
    }
    let mut names = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for rule in &policy.packages {
        if !names.insert(&rule.name) || !paths.insert(&rule.path) {
            errors.push(format!("duplicate architecture rule: {}", rule.name));
        }
        let directory = root.join(&rule.path);
        if !directory.join("README.md").is_file() {
            errors.push(format!(
                "{}: missing module responsibility README",
                rule.path
            ));
        }
        match rule.status.as_str() {
            "active" => {
                if !metadata.packages.iter().any(|p| p.name == rule.name) {
                    errors.push(format!(
                        "{}: active package is missing from workspace",
                        rule.name
                    ));
                }
            }
            "planned" => {
                if directory.join("Cargo.toml").exists() {
                    errors.push(format!(
                        "{}: planned module has a manifest; record activation first",
                        rule.name
                    ));
                }
            }
            _ => errors.push(format!("{}: invalid lifecycle status", rule.name)),
        }
    }
    for rule in &policy.packages {
        for dependency in &rule.internal {
            if !names.contains(dependency) {
                errors.push(format!(
                    "{}: unknown dependency boundary {dependency}",
                    rule.name
                ));
            }
        }
    }
    for package in &metadata.packages {
        let Some(rule) = policy.packages.iter().find(|r| r.name == package.name) else {
            errors.push(format!(
                "{}: package has no architecture rule",
                package.name
            ));
            continue;
        };
        if rule.status != "active" {
            errors.push(format!(
                "{}: workspace package is not marked active",
                package.name
            ));
        }
        let expected = root.join(&rule.path).join("Cargo.toml").canonicalize();
        let actual = Path::new(&package.manifest_path).canonicalize();
        if !matches!((expected, actual), (Ok(a), Ok(b)) if a == b) {
            errors.push(format!(
                "{}: manifest is outside its declared location",
                package.name
            ));
        }
        errors.extend(dependency_errors(rule, &package.dependencies));
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_inline_doc_and_nested_block_comments() {
        assert_eq!(
            comment_lines("fn f() {} // note\n/// docs\n/* a /* b */ c */\n//! module"),
            vec![1, 2, 3, 4]
        );
    }

    #[test]
    fn accepts_comment_markers_inside_rust_literals_and_handles_unicode() {
        let source = r###"let url = "https://example.test";
let raw = r#"/* data */ // string"#;
let bytes = br##"// binary"##;
let cstring = c"/* content */";
let symbol = '/';
let text = "Tiếng Việt";
"###;
        assert!(comment_lines(source).is_empty());
        assert_eq!(comment_lines(&format!("{source}// actual")), vec![7]);
    }

    #[test]
    fn rejects_core_dependencies_on_adapters_and_ui_libraries() {
        let rule = PackageRule {
            name: "roko-core".into(),
            path: "crates/roko-core".into(),
            status: "active".into(),
            internal: vec![],
            external: vec!["thiserror".into()],
        };
        let dependencies =
            ["roko-ui", "egui", "thiserror"].map(|name| Dependency { name: name.into() });
        let errors = dependency_errors(&rule, &dependencies);
        assert_eq!(errors.len(), 2);
        assert!(errors[0].contains("roko-ui"));
        assert!(errors[1].contains("egui"));
    }

    #[test]
    fn rejects_unregistered_packages() {
        let policy = Policy {
            godot: None,
            recovery_limits: None,
            export_limits: None,
            storage: None,
            max_source_lines: 350,
            max_test_lines: 600,
            packages: vec![],
        };
        let metadata = Metadata {
            packages: vec![Package {
                name: "shortcut".into(),
                manifest_path: "unused".into(),
                dependencies: vec![],
            }],
        };
        assert_eq!(
            architecture_errors(Path::new("."), &policy, &metadata),
            vec!["shortcut: package has no architecture rule"]
        );
    }

    #[test]
    fn rejects_engine_adapter_outside_tooling_or_without_implementation() {
        let policy = Policy {
            godot: Some(GodotPolicy {
                path: "forbidden-godot-placeholder".into(),
                status: "planned".into(),
                tested_version: String::new(),
            }),
            recovery_limits: None,
            export_limits: None,
            storage: None,
            max_source_lines: 350,
            max_test_lines: 600,
            packages: vec![],
        };
        let errors = architecture_errors(Path::new("."), &policy, &Metadata { packages: vec![] });
        assert!(
            errors
                .iter()
                .any(|error| error == "godot: invalid integration location/status/version")
        );
        assert!(
            errors
                .iter()
                .any(|error| error.contains("missing integration implementation/test"))
        );
    }
}
