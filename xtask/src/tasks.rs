use anyhow::{Context as _, Result};
use xshell::{cmd, Shell};

use crate::section::Section;

const CARGO: &str = env!("CARGO");
const WASM_PACKAGES: &[&str] = &["ironvnc-web"];
const DUVET_VERSION: &str = "0.2.0";
const CARGO_INSTALL_ROOT: &str = "./target/";

pub fn check_formatting(sh: &Shell) -> Result<()> {
    let _s = Section::new("FORMATTING");

    let output = cmd!(sh, "{CARGO} fmt --all -- --check").ignore_status().output()?;

    if !output.status.success() {
        anyhow::bail!("Bad formatting, please run '{CARGO} +stable fmt --all'");
    }

    println!("All good!");

    Ok(())
}

pub fn run_tests(sh: &Shell) -> Result<()> {
    let _s = Section::new("TESTS");
    cmd!(sh, "{CARGO} test --workspace --locked").run()?;
    println!("All good!");
    Ok(())
}

pub fn check_lints(sh: &Shell) -> Result<()> {
    let _s = Section::new("LINTS");
    cmd!(sh, "{CARGO} clippy --workspace --locked -- -D warnings").run()?;
    println!("All good!");
    Ok(())
}

pub fn check_wasm(sh: &Shell) -> Result<()> {
    let _s = Section::new("WASM-CHECK");

    cmd!(sh, "rustup target add wasm32-unknown-unknown").run()?;

    for package in WASM_PACKAGES {
        println!("Check {package}");

        cmd!(
            sh,
            "{CARGO} rustc --locked --target wasm32-unknown-unknown --package {package} --lib --crate-type cdylib"
        )
        .run()?;

        // When building a library, `-` in the artifact name are replaced by `_`
        let artifact_name = format!("{}.wasm", package.replace('-', "_"));

        let output = cmd!(sh, "wasm2wat ./target/wasm32-unknown-unknown/debug/{artifact_name}").output()?;
        let stdout = std::str::from_utf8(&output.stdout).context("wasm2wat output is not valid UTF-8")?;

        if stdout.contains("import \"env\"") {
            anyhow::bail!("Found undefined symbols in generated wasm file");
        }
    }

    println!("All good!");

    Ok(())
}

pub fn duvet_install(sh: &Shell) -> Result<()> {
    let _s = Section::new("DUVET-INSTALL");
    cmd!(
        sh,
        "{CARGO} install duvet --root {CARGO_INSTALL_ROOT} --version ={DUVET_VERSION}"
    )
    .run()?;
    Ok(())
}

pub fn duvet_report(sh: &Shell) -> Result<()> {
    let _s = Section::new("DUVET-REPORT");
    cmd!(
        sh,
        "{CARGO_INSTALL_ROOT}/bin/duvet report --spec-pattern 'specs/**/*.toml' --source-pattern 'crates/**/*.rs' --workspace --no-cargo --blob-link 'https://github.com/Devolutions/IronVNC/blob/master' --issue-link 'https://github.com/Devolutions/IronVNC/issues' --html compliance-report.html"
    )
    .run()?;
    Ok(())
}

pub fn clean_workspace(sh: &Shell) -> Result<()> {
    let _s = Section::new("CLEAN");
    cmd!(sh, "{CARGO} clean").run()?;
    Ok(())
}
