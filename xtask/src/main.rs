#[macro_use]
mod macros;

mod bin_install;
mod bin_version;
mod cli;
mod ffi;
mod section;
mod tasks;

use std::path::{Path, PathBuf};

use xshell::Shell;

use crate::cli::Action;

#[cfg(target_os = "windows")]
pub const LOCAL_CARGO_ROOT: &str = ".cargo\\local_root\\";
#[cfg(not(target_os = "windows"))]
pub const LOCAL_CARGO_ROOT: &str = ".cargo/local_root/";

const CARGO: &str = env!("CARGO");

fn main() -> anyhow::Result<()> {
    let args = match cli::parse_args() {
        Ok(action) => action,
        Err(e) => {
            cli::print_help();
            return Err(e);
        }
    };

    set_verbose(args.verbose);

    let sh = new_shell()?;

    match args.action {
        Action::ShowHelp => cli::print_help(),
        Action::CheckInstall => tasks::check_install(&sh)?,
        Action::CheckAll => {
            tasks::check_formatting(&sh)?;
            tasks::check_typos(&sh)?;
            tasks::run_tests(&sh)?;
            tasks::check_lints(&sh)?;
            tasks::check_wasm(&sh)?;
            tasks::fuzz_run(&sh, None, None)?;
            tasks::check_locks(&sh)?;
        }
        Action::CheckFmt => tasks::check_formatting(&sh)?,
        Action::CheckTypos => tasks::check_typos(&sh)?,
        Action::CheckTests => tasks::run_tests(&sh)?,
        Action::CheckLints => tasks::check_lints(&sh)?,
        Action::CheckWasm => tasks::check_wasm(&sh)?,
        Action::CheckLocks => tasks::check_locks(&sh)?,
        Action::WebInstall => tasks::web_install(&sh)?,
        Action::WebBuild { dev, features } => tasks::web_build(&sh, dev, features.as_deref())?,
        Action::FuzzInstall => tasks::fuzz_install(&sh)?,
        Action::FuzzRun { duration, target } => tasks::fuzz_run(&sh, duration, target)?,
        Action::FuzzCorpusMin { target } => tasks::fuzz_corpus_minify(&sh, target)?,
        Action::FuzzCorpusFetch => tasks::fuzz_corpus_fetch(&sh)?,
        Action::FuzzCorpusPush => tasks::fuzz_corpus_push(&sh)?,
        Action::DuvetInstall => tasks::duvet_install(&sh)?,
        Action::DuvetReport => tasks::duvet_report(&sh)?,
        Action::DeployGitHubPages => tasks::deploy_github_pages(&sh)?,
        Action::CovInstall => tasks::cov_install(&sh)?,
        Action::CovUpdate => tasks::cov_update(&sh)?,
        Action::CovReport { html_report } => tasks::cov_report(&sh, html_report)?,
        Action::CovReportGitHub { repo, pr } => tasks::cov_report_github(&sh, &repo, pr)?,
        Action::CovGrcov => tasks::cov_grcov(&sh)?,
        Action::Clean => tasks::clean_workspace(&sh)?,
        Action::FfiInstall => tasks::ffi_install(&sh)?,
        Action::FfiBuildBindings { skip_dotnet_build } => tasks::ffi_build_bindings(&sh, skip_dotnet_build)?,
        Action::FfiBuildDll { release } => tasks::ffi_build_dll(&sh, release)?,
    }

    Ok(())
}

fn project_root() -> PathBuf {
    Path::new(&env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(1)
        .unwrap()
        .to_path_buf()
}

fn new_shell() -> anyhow::Result<Shell> {
    let sh = Shell::new()?;

    sh.change_dir(project_root());
    create_folders(&sh)?;
    update_env_path(&sh)?;

    Ok(sh)
}

fn create_folders(sh: &Shell) -> anyhow::Result<()> {
    use anyhow::Context as _;

    sh.create_dir(LOCAL_CARGO_ROOT)
        .context(format!("create directory: {LOCAL_CARGO_ROOT}"))?;

    let local_bin = local_bin();
    sh.create_dir(&local_bin)
        .context(format!("create directory: {}", local_bin.display()))?;

    Ok(())
}

pub fn local_cargo_root() -> PathBuf {
    PathBuf::from(LOCAL_CARGO_ROOT)
}

pub fn local_bin() -> PathBuf {
    let mut path = local_cargo_root();
    path.push("bin");
    path
}

fn update_env_path(sh: &Shell) -> anyhow::Result<()> {
    use anyhow::Context as _;

    let original_path = sh.var_os("PATH").context("PATH variable")?;

    let paths_to_add = vec![sh.current_dir().join(local_bin())];

    let mut new_path = std::ffi::OsString::new();

    for path in paths_to_add {
        trace!("Add {} to PATH", path.display());
        new_path.push(path.as_os_str());

        #[cfg(target_os = "windows")]
        new_path.push(";");
        #[cfg(not(target_os = "windows"))]
        new_path.push(":");
    }

    new_path.push(original_path);
    trace!("New PATH: {}", new_path.to_string_lossy());

    sh.set_var("PATH", new_path);

    Ok(())
}

static VERBOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_verbose(value: bool) {
    VERBOSE.store(value, std::sync::atomic::Ordering::Release);
}

pub fn is_verbose() -> bool {
    VERBOSE.load(std::sync::atomic::Ordering::Acquire)
}
