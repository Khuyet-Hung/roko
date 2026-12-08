use roko_check::{Metadata, Policy, architecture_errors, comment_lines};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() -> Result<(), Box<dyn Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let policy: Policy = serde_json::from_slice(&fs::read(root.join("config/architecture.json"))?)?;
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .current_dir(&root)
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--locked",
            "--offline",
        ])
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let metadata: Metadata = serde_json::from_slice(&output.stdout)?;
    let mut errors = architecture_errors(&root, &policy, &metadata);
    let mut files = Vec::new();
    for directory in ["apps", "crates", "tools"] {
        collect_sources(&root.join(directory), &mut files)?;
    }
    files.sort();
    for file in &files {
        let source = fs::read_to_string(file)?;
        let relative = file
            .strip_prefix(&root)?
            .to_string_lossy()
            .replace('\\', "/");
        for line in comment_lines(&source) {
            errors.push(format!(
                "{relative}:{line}: code comments are forbidden; put explanations in docs"
            ));
        }
        let test_file = relative.contains("/tests/");
        let limit = if test_file {
            policy.max_test_lines
        } else {
            policy.max_source_lines
        };
        let lines = source.lines().count();
        if lines > limit {
            errors.push(format!(
                "{relative}: {lines} lines exceeds {limit}; split by responsibility"
            ));
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n").into());
    }
    println!(
        "PASS: {} Rust files, no comments, module locations, dependency boundaries and file sizes.",
        files.len()
    );
    Ok(())
}

fn collect_sources(directory: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            collect_sources(&entry.path(), files)?;
        } else if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            files.push(entry.path());
        }
    }
    Ok(())
}
