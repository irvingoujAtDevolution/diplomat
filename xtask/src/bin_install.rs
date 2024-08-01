//! This file is directly copied from
//! [IronRDP project](https://github.com/Devolutions/IronRDP/blob/master/xtask/src/bin_install.rs)
//!
//! TODO(@pacmancoder): Make shared package for `xtask`-related utilities.

use xshell::{cmd, Shell};

use crate::{local_bin, CARGO, LOCAL_CARGO_ROOT};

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
}

impl CargoPackage {
    pub const fn new(name: &'static str, version: &'static str) -> Self {
        Self {
            name,
            binary_name: name,
            version,
        }
    }

    pub const fn with_binary_name(self, name: &'static str) -> Self {
        Self {
            binary_name: name,
            ..self
        }
    }
}

pub fn cargo_install(sh: &Shell, package: &CargoPackage, options: CargoInstallOptions) -> anyhow::Result<()> {
    let package_name = package.name;
    let package_version = package.version;

    if is_installed(sh, package) {
        trace!("{package_name} is already installed");
        return Ok(());
    }

    if cargo_binstall_is_available(sh) {
        trace!("cargo-binstall is available");
        cmd!(
            sh,
            "{CARGO} binstall --no-confirm --root {LOCAL_CARGO_ROOT} {package_name}@{package_version}"
        )
        .run()?;
    } else {
        trace!("Install {package_name} using cargo install");

        let debug_build = (!options.release_build()).then_some("--debug");

        cmd!(
            sh,
            "{CARGO} install {debug_build...} --locked --root {LOCAL_CARGO_ROOT} {package_name}@{package_version}"
        )
        .run()?;
    }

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
