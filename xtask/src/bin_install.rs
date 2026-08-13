//! This file is directly copied from
//! [IronRDP project](https://github.com/Devolutions/IronRDP/blob/master/xtask/src/bin_install.rs)
//!
//! TODO(@pacmancoder): Make shared package for `xtask`-related utilities.

use anyhow::Context as _;
use xshell::{Shell, cmd};

use crate::{CARGO, LOCAL_CARGO_ROOT, local_bin};

pub struct CargoInstallOptionsBuilder {
    options: CargoInstallOptions,
}

impl CargoInstallOptionsBuilder {
    pub fn release_build(mut self, release_build: bool) -> Self {
        self.options.release_build = release_build;
        self
    }

    pub fn build(self) -> CargoInstallOptions {
        self.options
    }
}

#[derive(Clone, Debug, Default)]
pub struct CargoInstallOptions {
    release_build: bool,
}

impl CargoInstallOptions {
    pub fn builder() -> CargoInstallOptionsBuilder {
        CargoInstallOptionsBuilder {
            options: CargoInstallOptions::default(),
        }
    }

    pub fn release_build(&self) -> bool {
        self.release_build
    }
}

pub struct CargoPackage {
    pub name: &'static str,
    pub binary_name: &'static str,
    pub version: &'static str,
    pub source: CargoPackageSource,
}

#[derive(Clone, Copy, Debug)]
pub enum CargoPackageSource {
    Registry,
    GitTag { url: &'static str, tag: &'static str },
}

impl CargoPackage {
    pub const fn new(name: &'static str, version: &'static str) -> Self {
        Self {
            name,
            binary_name: name,
            version,
            source: CargoPackageSource::Registry,
        }
    }

    pub const fn with_binary_name(self, name: &'static str) -> Self {
        Self {
            binary_name: name,
            ..self
        }
    }

    pub const fn with_git_tag(self, url: &'static str, tag: &'static str) -> Self {
        Self {
            source: CargoPackageSource::GitTag { url, tag },
            ..self
        }
    }
}

pub fn cargo_install(sh: &Shell, package: &CargoPackage, options: CargoInstallOptions) -> anyhow::Result<()> {
    let package_name = package.name;

    if is_version_satisfied(sh, package)? {
        trace!("{package_name} is already installed with a matching version");
        return Ok(());
    }

    let force = is_installed(sh, package).then_some("--force");

    match package.source {
        CargoPackageSource::GitTag { url, tag } => {
            // cargo-binstall cannot install from the protected Devolutions tag.
            let debug_build = (!options.release_build()).then_some("--debug");
            cmd!(
                sh,
                "{CARGO} install {debug_build...} --locked {force...} --root {LOCAL_CARGO_ROOT} --git {url} --tag {tag} {package_name}"
            )
            .run()?;
            let source_marker_path = crate::local_cargo_root().join(format!("{}.source", package.binary_name));
            sh.write_file(source_marker_path, format!("git+{url}?tag={tag}"))
                .with_context(|| format!("record installed {} source", package.name))?;
        }
        CargoPackageSource::Registry => {
            let package_spec = format!("{package_name}@={}", package.version);

            if cargo_binstall_is_available(sh) {
                trace!("cargo-binstall is available");
                cmd!(
                    sh,
                    "{CARGO} binstall --no-confirm {force...} --root {LOCAL_CARGO_ROOT} {package_spec}"
                )
                .run()?;
            } else {
                trace!("Install {package_name} using cargo install");

                let debug_build = (!options.release_build()).then_some("--debug");

                cmd!(
                    sh,
                    "{CARGO} install {debug_build...} --locked {force...} --root {LOCAL_CARGO_ROOT} {package_spec}"
                )
                .run()?;
            }
        }
    }

    let version_marker_path = crate::local_cargo_root().join(format!("{}.version", package.binary_name));
    sh.write_file(version_marker_path, package.version)
        .with_context(|| format!("record installed {} version", package.name))?;

    anyhow::ensure!(
        is_version_satisfied(sh, package)?,
        "{} installed version does not satisfy {}",
        package.name,
        package.version
    );

    Ok(())
}

fn cargo_binstall_is_available(sh: &Shell) -> bool {
    cmd!(sh, "{CARGO} binstall -h")
        .quiet()
        .ignore_stderr()
        .ignore_stdout()
        .run()
        .is_ok()
}

/// Checks if a binary is installed in local root
pub fn is_installed(sh: &Shell, package: impl GetBinaryName) -> bool {
    let path = local_bin().join(package.binary_name());

    #[cfg(windows)]
    {
        sh.path_exists(path.with_extension("exe"))
    }

    #[cfg(not(windows))]
    {
        sh.path_exists(&path)
    }
}

/// Checks whether a locally installed binary satisfies the package's exact version.
///
/// A binary's `--version` output is authoritative when it can be parsed. The
/// marker is only used for tools that do not expose a parseable version.
pub fn is_version_satisfied(sh: &Shell, package: &CargoPackage) -> anyhow::Result<bool> {
    if !is_installed(sh, package) {
        return Ok(false);
    }

    if let CargoPackageSource::GitTag { url, tag } = package.source {
        let path = crate::local_cargo_root().join(format!("{}.source", package.binary_name));
        let expected_source = format!("git+{url}?tag={tag}");
        if sh.read_file(path).ok().as_deref().map(str::trim) != Some(expected_source.as_str()) {
            return Ok(false);
        }
    }

    if let Some(installed_version) = installed_binary_version(sh, package) {
        return Ok(installed_version == package.version);
    }

    let version_marker_path = crate::local_cargo_root().join(format!("{}.version", package.binary_name));
    return Ok(sh.read_file(version_marker_path).ok().as_deref().map(str::trim) == Some(package.version));

    fn installed_binary_version(sh: &Shell, package: &CargoPackage) -> Option<String> {
        let binary_path = get_local_binary_path(sh, package);
        let output = cmd!(sh, "{binary_path} --version")
            .quiet()
            .ignore_stderr()
            .read()
            .ok()?;

        output
            .split_whitespace()
            .find_map(|word| {
                let word = word.trim_matches(|character: char| {
                    !character.is_ascii_alphanumeric() && !matches!(character, '.' | '-' | '+')
                });
                let version = word.strip_prefix('v').unwrap_or(word);
                (version
                    .split('.')
                    .all(|part| !part.is_empty() && part.chars().all(|character| character.is_ascii_digit()))
                    && version.matches('.').count() == 2)
                    .then_some(version)
            })
            .map(|version| version.to_owned())
    }
}

/// Get the path to the binary in the cargo local root
pub fn get_local_binary_path(sh: &Shell, package: impl GetBinaryName) -> String {
    let path = sh.current_dir().join(local_bin().join(package.binary_name()));

    #[cfg(windows)]
    {
        path.with_extension("exe").display().to_string()
    }

    #[cfg(not(windows))]
    {
        path.display().to_string()
    }
}

#[doc(hidden)]
pub trait GetBinaryName {
    fn binary_name(self) -> &'static str;
}

impl GetBinaryName for &CargoPackage {
    fn binary_name(self) -> &'static str {
        self.binary_name
    }
}

impl GetBinaryName for &'static str {
    fn binary_name(self) -> &'static str {
        self
    }
}
