mod cli;
mod section;
mod tasks;

use std::path::{Path, PathBuf};

use xshell::Shell;

use crate::cli::Action;

fn main() -> anyhow::Result<()> {
    let action = match cli::parse_args() {
        Ok(action) => action,
        Err(e) => {
            cli::print_help();
            return Err(e);
        }
    };

    let sh = Shell::new()?;

    sh.change_dir(project_root());
    update_env_path(&sh)?;

    match action {
        Action::ShowHelp => cli::print_help(),
        Action::CheckAll => {
            tasks::check_formatting(&sh)?;
            tasks::run_tests(&sh)?;
            tasks::check_lints(&sh)?;
            tasks::check_wasm(&sh)?;
            tasks::fuzz_run(&sh)?;
            tasks::check_locks(&sh)?;
        }
        Action::CheckFmt => tasks::check_formatting(&sh)?,
        Action::CheckTests => tasks::run_tests(&sh)?,
        Action::CheckLints => tasks::check_lints(&sh)?,
        Action::CheckWasm => tasks::check_wasm(&sh)?,
        Action::CheckLocks => tasks::check_locks(&sh)?,
        Action::FuzzInstall => tasks::fuzz_install(&sh)?,
        Action::FuzzRun => tasks::fuzz_run(&sh)?,
        Action::FuzzCorpusMin => tasks::fuzz_corpus_minify(&sh)?,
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

fn update_env_path(sh: &Shell) -> anyhow::Result<()> {
    use anyhow::Context as _;

    let original_path = sh.var_os("PATH").context("PATH variable")?;

    let paths_to_add = vec![sh.current_dir().join("target/bin")];

    let mut new_path = std::ffi::OsString::new();

    for path in paths_to_add {
        new_path.push(path.as_os_str());

        #[cfg(target_os = "windows")]
        new_path.push(";");
        #[cfg(not(target_os = "windows"))]
        new_path.push(":");
    }

    new_path.push(original_path);

    sh.set_var("PATH", new_path);

    Ok(())
}
