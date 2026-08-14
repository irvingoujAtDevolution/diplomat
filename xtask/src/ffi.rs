use std::fs::{self, create_dir_all};
use std::path::{Path, PathBuf};

use anyhow::Context as _;

use crate::bin_install::{
    CargoInstallOptions, CargoPackageSource, cargo_install, get_local_binary_path, is_version_satisfied,
};
use crate::bin_version::DIPLOMAT_TOOL;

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
    assert_version_matches_ffi_crate(sh)?;
    cargo_install(sh, &DIPLOMAT_TOOL, CargoInstallOptions::default())
}

fn assert_version_matches_ffi_crate(sh: &xshell::Shell) -> anyhow::Result<()> {
    let ffi_cargo_toml = sh.read_file("ffi/Cargo.toml").context("read ffi/Cargo.toml")?;
    let manifest: toml::Value = toml::from_str(&ffi_cargo_toml).context("parse ffi/Cargo.toml")?;
    let dependencies = manifest
        .get("dependencies")
        .and_then(toml::Value::as_table)
        .context("ffi/Cargo.toml has no dependencies table")?;

    match DIPLOMAT_TOOL.source {
        CargoPackageSource::GitTag { url, tag } => {
            for dep in ["diplomat", "diplomat-runtime"] {
                let dependency = dependencies
                    .get(dep)
                    .and_then(toml::Value::as_table)
                    .with_context(|| format!("ffi/Cargo.toml `{dep}` must be a dependency table"))?;
                anyhow::ensure!(
                    dependency.get("git").and_then(toml::Value::as_str) == Some(url)
                        && dependency.get("tag").and_then(toml::Value::as_str) == Some(tag),
                    "ffi/Cargo.toml `{dep}` must use git `{url}` at tag `{tag}`"
                );
            }
        }
        CargoPackageSource::Registry => {
            let compatible_minor_version = DIPLOMAT_TOOL
                .version
                .rsplit_once('.')
                .map(|(minor_version, _)| minor_version)
                .context("parse pinned diplomat-tool version")?;
            for dep in ["diplomat", "diplomat-runtime"] {
                anyhow::ensure!(
                    dependencies.get(dep).and_then(toml::Value::as_str) == Some(compatible_minor_version),
                    "ffi/Cargo.toml `{dep}` must use diplomat-tool's compatible {compatible_minor_version} series"
                );
            }
        }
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
    assert_version_matches_ffi_crate(sh)?;

    if !is_version_satisfied(sh, &DIPLOMAT_TOOL)? {
        anyhow::bail!(
            "diplomat-tool is missing or does not satisfy {}. Run `cargo xtask ffi install`.",
            DIPLOMAT_TOOL.version
        );
    }
    // Invoke by absolute path so a stray `diplomat-tool` on PATH cannot shadow the pinned local tool.
    let diplomat_tool = get_local_binary_path(sh, &DIPLOMAT_TOOL);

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

    // Diplomat 0.16 narrows borrowed slice lengths without checking the
    // `nuint` value first. Keep generated views within .NET Span limits, and
    // dispose retain-token edges before throwing so a failed constructor does
    // not leave parent native allocations retained (finalizer would NRE on
    // unassigned `_edges` and swallow it).
    let borrowed_span_path = generated_code_dir.join("DiplomatBorrowedSpan.cs");
    let borrowed_span =
        fs::read_to_string(&borrowed_span_path).with_context(|| format!("read {}", borrowed_span_path.display()))?;
    let constructor = "    {\n        _ptr = ptr;\n        _len = (int)len;";
    let guarded_constructor = "    {\n        if (len > (nuint)int.MaxValue)\n        {\n            foreach (object edge in edges)\n            {\n                (edge as IDisposable)?.Dispose();\n            }\n            GC.SuppressFinalize(this);\n            throw new IndexOutOfRangeException(\"Borrowed Rust slice is too large for a .NET Span/Memory\");\n        }\n        _ptr = ptr;\n        _len = (int)len;";
    anyhow::ensure!(
        borrowed_span.contains(constructor),
        "DiplomatBorrowedSpan constructor changed; update the generated length guard"
    );
    fs::write(
        &borrowed_span_path,
        borrowed_span.replacen(constructor, guarded_constructor, 1),
    )
    .with_context(|| format!("write {}", borrowed_span_path.display()))?;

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
