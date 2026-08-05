use std::fs::{self, create_dir_all};
use std::path::{Path, PathBuf};

use anyhow::Context as _;

use crate::bin_install::{get_local_binary_path, is_installed};

// The generated C# must be produced by the same diplomat the `ffi` crate compiles
// against — a tool/macro mismatch silently emits ABI-skewed bindings. Both `install` and
// `build_bindings` assert this version matches `ffi/Cargo.toml`, so a one-sided bump fails
// loudly instead of generating skewed bindings.
const DIPLOMAT_VERSION: &str = "0.16.0";

#[cfg(target_os = "windows")]
const OUTPUT_LIB_NAME: &str = "ironvnc.dll";
#[cfg(target_os = "linux")]
const OUTPUT_LIB_NAME: &str = "libironvnc.so";
#[cfg(target_os = "macos")]
const OUTPUT_LIB_NAME: &str = "libironvnc.dylib";

#[cfg(target_os = "windows")]
const DOTNET_NATIVE_LIB_NAME: &str = "DevolutionsIronVnc.dll";
#[cfg(target_os = "linux")]
const DOTNET_NATIVE_LIB_NAME: &str = "libDevolutionsIronVnc.so";
#[cfg(target_os = "macos")]
const DOTNET_NATIVE_LIB_NAME: &str = "libDevolutionsIronVnc.dylib";

#[cfg(target_os = "windows")]
const DOTNET_NATIVE_LIB_PATH: &str = "dependencies/runtimes/win-x64/native/";
#[cfg(target_os = "linux")]
const DOTNET_NATIVE_LIB_PATH: &str = "dependencies/runtimes/linux-x64/native/";
#[cfg(target_os = "macos")]
const DOTNET_NATIVE_LIB_PATH: &str = "dependencies/runtimes/osx-x64/native/";

pub(crate) fn install(sh: &xshell::Shell) -> anyhow::Result<()> {
    install_diplomat_tool(sh)
}

fn install_diplomat_tool(sh: &xshell::Shell) -> anyhow::Result<()> {
    assert_version_matches_ffi_crate(sh)?;

    trace!("Install diplomat-tool {DIPLOMAT_VERSION}");

    // `--force` guarantees the binary on disk matches the requested version.
    sh.cmd(crate::CARGO)
        .arg("install")
        .arg("--debug")
        .arg("--locked")
        .arg("--force")
        .arg("--root")
        .arg(crate::LOCAL_CARGO_ROOT)
        .arg(format!("diplomat-tool@{DIPLOMAT_VERSION}"))
        .run()?;

    sh.write_file(diplomat_tool_version_marker(), DIPLOMAT_VERSION)
        .context("record installed diplomat-tool version")?;

    Ok(())
}

/// File recording which version the installed `diplomat-tool` was built from, so
/// `build_bindings` can reject a tool left over from a different checkout.
fn diplomat_tool_version_marker() -> PathBuf {
    crate::local_cargo_root().join("diplomat-tool.version")
}

/// Fails unless both diplomat dependency lines in `ffi/Cargo.toml` use
/// `DIPLOMAT_VERSION` — a per-dependency check so a half-updated version can't slip through.
fn assert_version_matches_ffi_crate(sh: &xshell::Shell) -> anyhow::Result<()> {
    let ffi_cargo_toml = sh.read_file("ffi/Cargo.toml").context("read ffi/Cargo.toml")?;

    for dep in ["diplomat", "diplomat-runtime"] {
        let line = ffi_cargo_toml
            .lines()
            .find(|line| line.trim_start().starts_with(&format!("{dep} = ")))
            .with_context(|| format!("`{dep}` dependency not found in ffi/Cargo.toml"))?;

        anyhow::ensure!(
            line.contains(DIPLOMAT_VERSION),
            "ffi/Cargo.toml `{dep}` does not use DIPLOMAT_VERSION ({DIPLOMAT_VERSION}) — the tool \
             and crate versions have drifted. Set both to the same diplomat version."
        );
    }

    Ok(())
}

pub(crate) fn build_dynamic_lib(sh: &xshell::Shell, release: bool) -> anyhow::Result<()> {
    println!("Build IronVnc DLL");

    let mut args = vec!["build", "--package", "ffi"];
    if release {
        args.push("--release");
    }
    sh.cmd("cargo").args(&args).run()?;

    let profile_dir = if release { "release" } else { "debug" };

    let root_dir = sh.current_dir();
    let target_dir = root_dir.join("target");
    let profile_dir = target_dir.join(profile_dir);

    let output_lib_path = profile_dir.join(OUTPUT_LIB_NAME);

    let dotnet_native_lib_dir_path: PathBuf = DOTNET_NATIVE_LIB_PATH.parse()?;
    let dotnet_native_lib_path = root_dir.join(&dotnet_native_lib_dir_path).join(DOTNET_NATIVE_LIB_NAME);

    create_dir_all(&dotnet_native_lib_dir_path)
        .with_context(|| format!("failed to create directory {}", dotnet_native_lib_dir_path.display()))?;

    fs::copy(&output_lib_path, &dotnet_native_lib_path).with_context(|| {
        format!(
            "failed to copy {} to {}",
            output_lib_path.display(),
            dotnet_native_lib_path.display()
        )
    })?;

    println!(
        "Copied {} to {}",
        output_lib_path.display(),
        dotnet_native_lib_path.display()
    );

    Ok(())
}

pub(crate) fn build_bindings(sh: &xshell::Shell, skip_dotnet_build: bool) -> anyhow::Result<()> {
    // Catch a crate version that drifted after the last `install`, before regenerating anything.
    assert_version_matches_ffi_crate(sh)?;

    // A tool left over from an earlier version would silently regenerate ABI-skewed bindings,
    // so require both the binary and the marker `install` wrote for this exact version.
    let installed_version = sh.read_file(diplomat_tool_version_marker()).ok();
    if !is_installed(sh, "diplomat-tool") || installed_version.as_deref().map(str::trim) != Some(DIPLOMAT_VERSION) {
        anyhow::bail!("diplomat-tool is missing or has the wrong version. Run `cargo xtask ffi install`.");
    }
    // Invoke by absolute path so a stray `diplomat-tool` on PATH can't shadow the pinned one.
    let diplomat_tool = get_local_binary_path(sh, "diplomat-tool");

    let dotnet_generated_path = "./dotnet/Devolutions.IronVnc/Generated/";
    let diplomat_config = "./dotnet-interop-conf.toml";

    sh.change_dir("./ffi");
    let cwd = sh.current_dir();
    let generated_code_dir = cwd.join(dotnet_generated_path);
    if !generated_code_dir.exists() {
        anyhow::bail!("The directory {:?} does not exist", generated_code_dir);
    }
    remove_cs_files(&generated_code_dir)?;

    sh.cmd(diplomat_tool)
        .arg("dotnet")
        .arg(dotnet_generated_path)
        .arg("-c")
        .arg(diplomat_config)
        .run()?;

    if skip_dotnet_build {
        return Ok(());
    }

    sh.change_dir("./dotnet/Devolutions.IronVnc/");

    sh.cmd("dotnet").arg("build").run()?;

    Ok(())
}

/// Removes all `.cs` files in the given directory.
fn remove_cs_files(dir: &Path) -> anyhow::Result<()> {
    if dir.is_dir() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("cs") {
                println!("Removing file: {path:?}");
                fs::remove_file(path)?;
            }
        }
    }

    Ok(())
}
