//! Smoke test wrapping around `example/tests/smoke_test.gd`. This primarily
//! sets up the smoke test, and is written in Rust so it can run in `cargo test`.
//!
//! Finds every capable `godot` binary on PATH and runs the GDScript test
//! once per binary found:
//!  - Vanilla Godot (`godot4` or `godot`) — compatible with GDExtension
//!    (Rust), and with Kotlin through the Godot-JVM addon, which needs Godot
//!    4.7+. Exercises the Kotlin (GameService) checks if `gradle` is on PATH.
//!  - Godot .NET/Mono (`godot-mono`) — compatible with C# and GDExtension
//!    (Rust). Exercises the C# (Achievements) checks.

use std::env::{split_paths, var_os};
use std::fs::metadata;
use std::path::{Path, PathBuf};
use std::process::Command;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn example_dir() -> PathBuf {
    // manifest_dir is `<framework_root>/example/rust/game`.
    manifest_dir()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn framework_root() -> PathBuf {
    example_dir().parent().unwrap().to_path_buf()
}

/// Manual PATH scan for `name`.
fn find_on_path(name: &str) -> Option<PathBuf> {
    let path_var = var_os("PATH")?;
    split_paths(&path_var)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file() && is_executable(candidate))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata(path)
        .map(|m| m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(_path: &Path) -> bool {
    true
}

fn run(command: &str) {
    let mut parts = command.split(' ');
    let program = parts.next().expect("empty command");
    let status = Command::new(program)
        .args(parts)
        .status()
        .unwrap_or_else(|e| panic!("failed to spawn {command}: {e}"));
    assert!(status.success(), "{command} failed");
}

/// Running `gradle` multiple times can be flaky. The Godot-JVM plugin's
/// kspKotlin task often produces "Internal compiler error" / kspCaches
/// FileNotFoundException.
///
/// To reduce flakiness, run `gradle --stop`, delete the Gradle outputs and retry
/// the command up to 3 times total.
const GRADLE_MAX_ATTEMPTS: u32 = 3;

fn run_gradle(args: &[&str], cwd: &Path) {
    let command = format!("gradle {}", args.join(" "));
    for attempt in 1..=GRADLE_MAX_ATTEMPTS {
        let status = Command::new("gradle")
            .args(args)
            .current_dir(cwd)
            .status()
            .unwrap_or_else(|e| panic!("failed to spawn {command}: {e}"));
        if status.success() {
            return;
        }
        if attempt < GRADLE_MAX_ATTEMPTS {
            eprintln!(
                "{command}: failed (attempt {attempt}/{GRADLE_MAX_ATTEMPTS}), retrying after \
                 `gradle --stop` (known kspKotlin daemon flake)"
            );
            run("gradle --stop");
            run("rm -rf bin build .gradle .kotlin");
        }
    }
    panic!("{command} failed {GRADLE_MAX_ATTEMPTS} times in a row (not the known flake)");
}

#[test]
fn godot_smoke_test() {
    let godot_bin = find_on_path("godot4").or_else(|| find_on_path("godot"));
    let Some(godot_bin) = godot_bin else {
        eprintln!("godot_smoke_test: skipping — no godot4/godot binary on PATH.");
        return;
    };
    let has_gradle = find_on_path("gradle").is_some();
    let godot_mono_bin = find_on_path("godot-mono");

    let framework_root = framework_root();
    let example_dir = example_dir();

    // Build protoc plugin that generates Rust/Kotlin/C# service bindings.
    run(&format!(
        "cargo build -p protoc-gen-rosetta-rpc --manifest-path {}",
        framework_root.join("Cargo.toml").display()
    ));

    // Set up the example/ directory.
    run(&format!(
        "python3 {}",
        example_dir.join("generate.py").display()
    ));

    // Build example/ Rust source.
    run(&format!(
        "cargo build -p game --manifest-path {}",
        framework_root.join("Cargo.toml").display()
    ));

    // Each binary gets its own full smoke-test run, along with the service that
    // must be registered in it. Without that, a runtime that fails to load would
    // only skip its checks.
    let mut runs: Vec<(&Path, Option<&str>)> = Vec::new();

    if has_gradle {
        eprintln!(
            "godot_smoke_test: building Kotlin source, will run with '{}' — Kotlin integration will be exercised in-process.",
            godot_bin.display()
        );
        run_gradle(&["installAddon", "build"], &example_dir);
        runs.push((&godot_bin, Some("GameService")));
    } else {
        eprintln!(
            "godot_smoke_test: using '{}' (no gradle on PATH — Kotlin integration checks will be skipped).",
            godot_bin.display()
        );
        runs.push((&godot_bin, None));
    }

    if let Some(bin) = &godot_mono_bin {
        eprintln!(
            "godot_smoke_test: building C# source, will run with '{}' — C# integration will be exercised in-process.",
            bin.display()
        );
        run(&format!(
            "dotnet build {}",
            example_dir.join("rosetta-rpc-example.csproj").display()
        ));
        runs.push((bin, Some("Achievements")));
    }

    // Run smoke_test.gd on all the Godot binaries we have.
    for (bin, required_service) in runs {
        let mut command = format!(
            "{} --headless --path {} --script res://tests/smoke_test.gd",
            bin.display(),
            example_dir.display()
        );
        if let Some(service) = required_service {
            command.push_str(&format!(" -- --require-service={service}"));
        }
        run(&command);
    }
}
