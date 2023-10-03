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
