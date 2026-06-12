use core::fmt;
use std::fs;

use anyhow::Context as _;
use xshell::{Shell, cmd};

use crate::bin_install::{CargoInstallOptions, cargo_install, get_local_binary_path, is_installed};
use crate::bin_version::{CARGO_FUZZ, CARGO_LLVM_COV, DUVET, NIGHTLY_TOOLCHAIN, TYPOS_CLI, WABT_VERSION, WASM_PACK};
use crate::section::Section;
use crate::{CARGO, local_cargo_root};

const WASM_PACKAGES: &[&str] = &["ironvnc-web"];
const IRONVNC_WEB_PATH: &str = "./crates/ironvnc-web";
const IRONVNC_WEB_PACKAGE_JS_PATH: &str = "./crates/ironvnc-web/pkg/ironvnc_web.js";
const IRON_REMOTE_DESKTOP_VNC_PATH: &str = "./web-client/iron-remote-desktop-vnc";
const FUZZ_TARGETS: &[&str] = &[
    "message_decoding",
    "round_trip",
    "client_connector",
    "framebuffer_update",
    "encodings",
];
const COV_IGNORE_REGEX: &str = "(xtask|crates/ironvnc-viewer|crates/ironvnc-softbuffer|crates/ironvnc-web|crates/ironvnc-async|crates/ironvnc-testsuite-core|crates/ironvnc-testsuite-extra|crates/ironvnc-fuzzing|crates/ironvnc-ui)";
const TESTSUITE_PACKAGES_ARGS: &[&str] = &["-p", "ironvnc-testsuite-core", "-p", "ironvnc-testsuite-extra"];

#[cfg(not(target_os = "windows"))]
const NPM: &str = "npm";
#[cfg(target_os = "windows")]
const NPM: &str = "npm.cmd";

pub fn check_install(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("INSTALL");

    install_formatting(sh)?;
    install_typos(sh)?;
    install_wasm2wat(sh)?;
    web_install(sh)?;

    Ok(())
}

pub fn install_formatting(sh: &Shell) -> anyhow::Result<()> {
    cmd!(sh, "rustup toolchain install {NIGHTLY_TOOLCHAIN}").run()?;
    cmd!(sh, "rustup component add --toolchain {NIGHTLY_TOOLCHAIN} rustfmt").run()?;

    Ok(())
}

pub fn check_formatting(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("FORMATTING");

    let output = cmd!(sh, "rustup run {NIGHTLY_TOOLCHAIN} cargo fmt --all -- --check")
        .ignore_status()
        .output()?;

    if !output.status.success() {
        anyhow::bail!(
            "Please, run `rustup run {NIGHTLY_TOOLCHAIN} cargo fmt --all`. \
            If the nightly toolchain is not installed, run `cargo xtask check install`."
        );
    }

    println!("All good!");

    Ok(())
}

pub fn run_tests(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("TESTS");
    cmd!(sh, "{CARGO} test").args(TESTSUITE_PACKAGES_ARGS).run()?;
    println!("All good!");
    Ok(())
}

pub fn check_lints(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("LINTS");
    cmd!(sh, "{CARGO} clippy --workspace --all-targets -- -D warnings").run()?;
    println!("All good!");
    Ok(())
}

pub fn check_typos(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("TYPOS-CLI");

    if !is_installed(sh, "typos") {
        anyhow::bail!("`typos-cli` binary is missing. Please run `cargo xtask check install`.");
    }

    let typos_path = get_local_binary_path(sh, &TYPOS_CLI);
    cmd!(sh, "{typos_path}").run()?;

    println!("All good!");
    Ok(())
}

pub fn install_typos(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("TYPOS-CLI-INSTALL");

    cargo_install(sh, &TYPOS_CLI, CargoInstallOptions::default())?;

    Ok(())
}

pub fn check_locks(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("CHECK-LOCK");

    const LOCK_FILES: &[&str] = &["Cargo.lock", "fuzz/Cargo.lock"];

    let output = cmd!(sh, "git status --porcelain --untracked-files=no")
        .args(LOCK_FILES)
        .read()?;

    if !output.is_empty() {
        cmd!(sh, "git status").run()?;
        anyhow::bail!("one or more lock files are changed, you should commit those");
    }

    println!("All good!");

    Ok(())
}

pub fn check_wasm(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("WASM-CHECK");

    cmd!(sh, "rustup target add wasm32-unknown-unknown").run()?;

    if !is_installed(sh, "wasm2wat") {
        anyhow::bail!("`wasm2wat` binary is missing. Please run `xtask check install`.");
    }

    for package in WASM_PACKAGES {
        println!("Check {package}");

        cmd!(
            sh,
            "{CARGO} rustc --target wasm32-unknown-unknown --package {package} --lib --crate-type cdylib"
        )
        .run()?;

        // When building a library, `-` in the artifact name are replaced by `_`
        let artifact_name = format!("{}.wasm", package.replace('-', "_"));

        let stdout = cmd!(sh, "wasm2wat ./target/wasm32-unknown-unknown/debug/{artifact_name}").read()?;

        if stdout.contains("import \"env\"") {
            anyhow::bail!("Found undefined symbols in generated wasm file");
        }
    }

    println!("All good!");

    Ok(())
}

pub fn fuzz_install(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("FUZZ-INSTALL");
    windows_skip!();

    cargo_install(
        sh,
        &CARGO_FUZZ,
        CargoInstallOptions::builder().release_build(true).build(),
    )?;

    cmd!(sh, "rustup toolchain install {NIGHTLY_TOOLCHAIN} --profile=minimal").run()?;

    Ok(())
}

pub fn fuzz_run(sh: &Shell, duration: Option<u32>, target: Option<String>) -> anyhow::Result<()> {
    let _s = Section::new("FUZZ-RUN");
    windows_skip!();

    if !is_installed(sh, &CARGO_FUZZ) {
        anyhow::bail!("`cargo-fuzz` binary is missing. Please run `cargo xtask fuzz install`.");
    }

    let _guard = sh.push_dir("./fuzz");

    let duration = duration.unwrap_or(5).to_string();
    let target_from_user = target.as_deref().map(|value| [value]);

    let targets = if let Some(target) = &target_from_user {
        target
    } else {
        FUZZ_TARGETS
    };

    for target in targets {
        cmd!(
            sh,
            "rustup run {NIGHTLY_TOOLCHAIN} cargo fuzz run {target} -- -max_total_time={duration}"
        )
        .run()?;
    }

    println!("All good!");

    Ok(())
}

pub fn fuzz_corpus_minify(sh: &Shell, target: Option<String>) -> anyhow::Result<()> {
    let _s = Section::new("FUZZ-CORPUS-MINIFY");
    windows_skip!();

    let _guard = sh.push_dir("./fuzz");

    let target_from_user = target.as_deref().map(|value| [value]);

    let targets = if let Some(target) = &target_from_user {
        target
    } else {
        FUZZ_TARGETS
    };

    for target in targets {
        cmd!(sh, "rustup run {NIGHTLY_TOOLCHAIN} cargo fuzz cmin {target}").run()?;
    }

    Ok(())
}

pub fn fuzz_corpus_fetch(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("FUZZ-CORPUS-FETCH");
    windows_skip!();

    cmd!(
        sh,
        "az storage blob download-batch --account-name fuzzingcorpus --source ironvnc --destination fuzz --output none"
    )
    .run()?;

    Ok(())
}

pub fn fuzz_corpus_push(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("FUZZ-CORPUS-PUSH");
    windows_skip!();

    cmd!(
        sh,
        "az storage blob sync --account-name fuzzingcorpus --container ironvnc --source fuzz/corpus --destination corpus --delete-destination true --output none"
    )
    .run()?;

    cmd!(
        sh,
        "az storage blob sync --account-name fuzzingcorpus --container ironvnc --source fuzz/artifacts --destination artifacts --delete-destination true --output none"
    )
    .run()?;

    Ok(())
}

pub fn duvet_install(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("DUVET-INSTALL");
    cargo_install(sh, &DUVET, CargoInstallOptions::default())?;
    Ok(())
}

pub fn duvet_report(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("DUVET-REPORT");

    sh.create_dir("docs/")?;

    cmd!(
        sh,
        "duvet report --spec-pattern 'specs/**/*.toml' --source-pattern 'crates/**/*.rs' --workspace --no-cargo --blob-link 'https://github.com/Devolutions/IronVNC/blob/master' --issue-link 'https://github.com/Devolutions/IronVNC/issues' --html docs/compliance-report.html"
    )
    .run()?;

    Ok(())
}

pub fn deploy_github_pages(sh: &Shell) -> anyhow::Result<()> {
    let initial_branch = cmd!(sh, "git rev-parse --abbrev-ref HEAD").read()?;

    println!("Switch branch");
    let _ = cmd!(sh, "git branch -D gh-pages").run();
    cmd!(sh, "git checkout --orphan gh-pages").run()?;

    let result = || -> anyhow::Result<()> {
        println!("Deploy GitHub pages");

        cmd!(sh, "git rm --force --cached -r .").run()?;

        duvet_install(sh)?;
        duvet_report(sh)?;
        cov_grcov(sh)?;
        sh.remove_path("docs/.gitignore")?;
        sh.copy_file("README.md", "docs/README.md")?;

        cmd!(sh, "git add docs/").run()?;
        cmd!(sh, "git commit -m 'docs: generate GitHub pages'").run()?;
        cmd!(sh, "git push --force --set-upstream origin gh-pages").run()?;

        Ok(())
    }();

    println!("Clean working tree");
    cmd!(sh, "git clean -df").run()?;

    println!("Switch back to initial branch");
    cmd!(sh, "git checkout {initial_branch}").run()?;

    result?;

    Ok(())
}

pub fn cov_install(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("COV-INSTALL");

    if !is_installed(sh, "cargo-llvm-cov") {
        cargo_install(sh, &CARGO_LLVM_COV, CargoInstallOptions::default())?;
    }

    if !is_installed(sh, "cargo-fuzz") {
        cargo_install(
            sh,
            &CARGO_FUZZ,
            CargoInstallOptions::builder().release_build(true).build(),
        )?;
    }

    cmd!(sh, "rustup toolchain install {NIGHTLY_TOOLCHAIN} --profile=minimal").run()?;
    cmd!(
        sh,
        "rustup component add --toolchain {NIGHTLY_TOOLCHAIN} llvm-tools-preview"
    )
    .run()?;
    cmd!(sh, "rustup component add llvm-tools-preview").run()?;

    Ok(())
}

struct CoverageReport {
    total_lines: u64,
    covered_lines: u64,
    covered_lines_percent: f64,
    original_json_data: String,
}

impl CoverageReport {
    fn from_json_value(lines: &tinyjson::JsonValue) -> anyhow::Result<Self> {
        let total_lines = *lines["count"].get::<f64>().context("invalid value for `count`")? as u64;
        let covered_lines = *lines["covered"].get::<f64>().context("invalid value for `covered`")? as u64;
        let covered_lines_percent = *lines["percent"].get::<f64>().context("invalid value for `covered`")?;

        let original_json_data = lines.stringify().context("original json data")?;

        Ok(Self {
            total_lines,
            covered_lines,
            covered_lines_percent,
            original_json_data,
        })
    }

    fn generate(sh: &Shell) -> anyhow::Result<Self> {
        let output = cmd!(
            sh,
            "rustup run {NIGHTLY_TOOLCHAIN} cargo llvm-cov
                --ignore-filename-regex {COV_IGNORE_REGEX}
                --json"
        )
        .args(TESTSUITE_PACKAGES_ARGS)
        .read()?;

        let report: tinyjson::JsonValue = output.parse().context("invalid JSON from cargo-llvm-cov")?;

        let lines = &report["data"][0]["totals"]["lines"];

        Self::from_json_value(lines)
    }

    fn past_report(sh: &Shell) -> anyhow::Result<Self> {
        cmd!(sh, "git fetch origin cov-data").run()?;

        let output = cmd!(sh, "git show origin/cov-data:report.json").read()?;

        let lines: tinyjson::JsonValue = output
            .parse()
            .context("invalid JSON from origin/cov-data:report.json")?;

        Self::from_json_value(&lines)
    }
}

impl fmt::Display for CoverageReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Total lines: {}", self.total_lines)?;
        writeln!(
            f,
            "Covered lines: {} ({:.2}%)",
            self.covered_lines, self.covered_lines_percent
        )?;
        Ok(())
    }
}

pub fn cov_update(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("COV-UPDATE");

    let report = CoverageReport::generate(sh)?;
    println!("New:\n{report}");

    let initial_branch = cmd!(sh, "git rev-parse --abbrev-ref HEAD").read()?;

    println!("Switch branch");
    let _ = cmd!(sh, "git branch -D cov-data").run();
    cmd!(sh, "git checkout --orphan cov-data").run()?;

    let result = || -> anyhow::Result<()> {
        cmd!(sh, "git rm --cached -r .").run()?;

        sh.write_file("./report.json", report.original_json_data)?;

        cmd!(sh, "git add ./report.json").run()?;
        cmd!(sh, "git commit -m 'cov: update report data'").run()?;
        cmd!(sh, "git push --force --set-upstream origin cov-data").run()?;

        Ok(())
    }();

    println!("Clean working tree");
    cmd!(sh, "git clean -df").run()?;

    println!("Switch back to initial branch");
    cmd!(sh, "git checkout {initial_branch}").run()?;

    result?;

    Ok(())
}

pub fn cov_report(sh: &Shell, html_report: bool) -> anyhow::Result<()> {
    let _s = Section::new("COV-REPORT");

    if html_report {
        cmd!(
            sh,
            "rustup run {NIGHTLY_TOOLCHAIN} cargo llvm-cov
                --ignore-filename-regex {COV_IGNORE_REGEX}
                --html"
        )
        .args(TESTSUITE_PACKAGES_ARGS)
        .run()?;
    } else {
        let report = CoverageReport::generate(sh)?;
        let past_report = CoverageReport::past_report(sh)?;

        println!("Past:\n{past_report}");
        println!("New:\n{report}");
        println!(
            "Diff: {:+.2}%",
            report.covered_lines_percent - past_report.covered_lines_percent
        );
    }

    Ok(())
}

pub fn cov_report_github(sh: &Shell, repo: &str, pr_id: u32) -> anyhow::Result<()> {
    use std::fmt::Write as _;

    const COMMENT_HEADER: &str = "## Coverage Report :robot: :gear:";

    let _s = Section::new("COV-REPORT");

    let report = CoverageReport::generate(sh)?;
    let past_report = CoverageReport::past_report(sh)?;

    let diff = report.covered_lines_percent - past_report.covered_lines_percent;

    let comments = cmd!(sh, "gh api")
        .arg("-H")
        .arg("Accept: application/vnd.github.v3+json")
        .arg(format!("/repos/{repo}/issues/{pr_id}/comments"))
        .read()?;

    let comments: tinyjson::JsonValue = comments.parse().context("GitHub comments")?;
    let comments = comments.get::<Vec<_>>().context("comments list")?;

    let mut prev_comment_id = None;

    for comment in comments {
        let body = comment["body"].get::<String>().context("comment body")?;

        if body.starts_with(COMMENT_HEADER) {
            let comment_id = *comment["id"].get::<f64>().context("id")? as u64;
            prev_comment_id = Some(comment_id);
            break;
        }
    }

    let mut body = String::new();

    writeln!(body, "{COMMENT_HEADER}")?;
    writeln!(body, "**Past**:\n{past_report}")?;
    writeln!(body, "**New**:\n{report}")?;
    writeln!(
        body,
        "**Diff**: {:+.2}%",
        report.covered_lines_percent - past_report.covered_lines_percent
    )?;
    writeln!(body, "\n[this comment will be updated automatically]")?;

    let command = cmd!(sh, "gh api")
        .arg("-H")
        .arg("Accept: application/vnd.github.v3+json")
        .arg("-f")
        .arg(format!("body={body}"));

    if let Some(comment_id) = prev_comment_id {
        println!("Update existing comment");

        command
            .arg("--method")
            .arg("PATCH")
            .arg(format!("/repos/{repo}/issues/comments/{comment_id}"))
            .ignore_stdout()
            .run()?;
    } else if diff.abs() > 0.005 {
        println!("Create new comment");

        command
            .arg("--method")
            .arg("POST")
            .arg(format!("/repos/{repo}/issues/{pr_id}/comments"))
            .ignore_stdout()
            .run()?;
    } else {
        println!("Coverage didn’t change, skip GitHub comment");
    }

    Ok(())
}

pub fn cov_grcov(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("COV-GRCOV");

    println!("Remove leftovers");
    sh.remove_path("./fuzz/coverage/")?;
    sh.remove_path("./coverage/")?;

    sh.create_dir("./coverage/binaries")?;

    {
        // Fuzz coverage

        let _guard = sh.push_dir("./fuzz");

        cmd!(sh, "{CARGO} clean").run()?;

        for target in FUZZ_TARGETS {
            cmd!(sh, "rustup run {NIGHTLY_TOOLCHAIN} cargo fuzz coverage {target}").run()?;
        }

        cmd!(sh, "cp -r ./target ../coverage/binaries/").run()?;
    }

    {
        // Test coverage

        cmd!(sh, "{CARGO} clean").run()?;

        cmd!(sh, "rustup run {NIGHTLY_TOOLCHAIN} cargo test")
            .args(TESTSUITE_PACKAGES_ARGS)
            .env("CARGO_INCREMENTAL", "0")
            .env("RUSTFLAGS", "-C instrument-coverage")
            .env("LLVM_PROFILE_FILE", "./coverage/default-%m-%p.profraw")
            .run()?;

        cmd!(sh, "cp -r ./target/debug ./coverage/binaries/").run()?;
    }

    cmd!(
        sh,
        "grcov . ./fuzz
        --source-dir .
        --binary-path ./coverage/binaries/
        --output-type html
        --branch
        --ignore-not-existing
        --ignore xtask/*
        --ignore crates/ironvnc-viewer/*
        --ignore crates/ironvnc-softbuffer/*
        --ignore crates/ironvnc-web/*
        --ignore crates/ironvnc-async/*
        --ignore crates/ironvnc-testsuite-core/*
        --ignore crates/ironvnc-testsuite-extra/*
        --ignore crates/ironvnc-fuzzing/*
        --ignore target/*
        --ignore fuzz/fuzz_targets/*
        --ignore fuzz/target/*
        --ignore .cargo/*
        --excl-start begin-no-coverage
        --excl-stop end-no-coverage
        -o ./docs/coverage"
    )
    .run()?;

    println!("Code coverage report available in `./docs/coverage` folder");

    println!("Clean up");

    sh.remove_path("./coverage/")?;
    sh.remove_path("./fuzz/coverage/")?;
    sh.remove_path("./xtask/coverage/")?;

    sh.read_dir("./crates")?
        .into_iter()
        .try_for_each(|crate_path| -> xshell::Result<()> {
            for path in sh.read_dir(crate_path)? {
                if path.ends_with("coverage") {
                    sh.remove_path(path)?;
                }
            }
            Ok(())
        })?;

    Ok(())
}

pub fn clean_workspace(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("CLEAN");

    println!("Removing WASM package folder…");
    sh.remove_path("./crates/ironvnc-web/pkg")?;
    println!("Done.");

    println!("Removing NPM folders…");
    sh.remove_path("./web-client/iron-remote-desktop-vnc/node_modules")?;
    sh.remove_path("./web-client/iron-remote-desktop-vnc/dist")?;
    println!("Done.");

    cmd!(sh, "{CARGO} clean").run()?;
    Ok(())
}

fn install_wasm2wat(sh: &Shell) -> anyhow::Result<()> {
    println!("Installing wasm2wat in local root...");

    let _guard = sh.push_dir(local_cargo_root());

    let platform_suffix = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos-14"
    } else {
        "ubuntu-20.04"
    };

    let url = format!(
        "https://github.com/WebAssembly/wabt/releases/download/{WABT_VERSION}/wabt-{WABT_VERSION}-{platform_suffix}.tar.gz"
    );

    cmd!(sh, "curl --location --remote-header-name {url} --output wabt.tar.gz").run()?;

    sh.create_dir("wabt")?;
    cmd!(sh, "tar xf wabt.tar.gz -C ./wabt --strip-components 1").run()?;

    println!("Copy wasm2wat to local bin");

    if cfg!(target_os = "windows") {
        sh.copy_file("./wabt/bin/wasm2wat.exe", "./bin/wasm2wat.exe")?;
    } else {
        sh.copy_file("./wabt/bin/wasm2wat", "./bin/wasm2wat")?;
    }

    println!("Clean artifacts");

    sh.remove_path("./wabt.tar.gz")?;
    sh.remove_path("./wabt")?;

    Ok(())
}

pub fn web_install(sh: &Shell) -> anyhow::Result<()> {
    let _s = Section::new("WEB-INSTALL");

    run_cmd_in!(sh, IRON_REMOTE_DESKTOP_VNC_PATH, "{NPM} install")?;

    cargo_install(sh, &WASM_PACK, CargoInstallOptions::default())?;

    Ok(())
}

pub fn web_build(sh: &Shell, wasm_pack_dev: bool, features: Option<&str>) -> anyhow::Result<()> {
    {
        let rust_flags = if wasm_pack_dev {
            "-Ctarget-feature=+simd128,+bulk-memory --cfg getrandom_backend=\"wasm_js\""
        } else {
            "-Ctarget-feature=+simd128,+bulk-memory --cfg getrandom_backend=\"wasm_js\" \
                -Copt-level=s -Ccodegen-units=1 -Cllvm-args=-enable-dfa-jump-thread"
        };

        let _env_guard = sh.push_env("RUSTFLAGS", rust_flags);
        let _dir_guard = sh.push_dir(IRONVNC_WEB_PATH);
        let mode = if wasm_pack_dev { "--dev" } else { "--release" };
        let feature_args: Vec<&str> = match features {
            Some(features) if !features.is_empty() => vec!["--features", features],
            _ => Vec::new(),
        };
        cmd!(sh, "wasm-pack build --target web {mode}")
            .args(feature_args)
            .run()?;
    }

    let ironvnc_web_js_file_path = sh.current_dir().join(IRONVNC_WEB_PACKAGE_JS_PATH);

    let ironvnc_web_js_content = fs::read_to_string(&ironvnc_web_js_file_path)?;

    // Modify the js file to get rid of the `URL` object.
    // Vite doesn't work properly with inlined urls in `new URL(url, import.meta.url)`.
    let ironvnc_web_js_content =
        format!("import wasmUrl from './ironvnc_web_bg.wasm?url';\n\n{ironvnc_web_js_content}",);
    let ironvnc_web_js_content =
        ironvnc_web_js_content.replace("new URL('ironvnc_web_bg.wasm', import.meta.url)", "wasmUrl");

    fs::write(&ironvnc_web_js_file_path, ironvnc_web_js_content)?;

    run_cmd_in!(sh, IRON_REMOTE_DESKTOP_VNC_PATH, "{NPM} run build-alone")?;

    Ok(())
}

pub fn ffi_build_bindings(sh: &Shell) -> anyhow::Result<()> {
    crate::ffi::build_bindings(sh, false)
}

pub fn ffi_build_dll(sh: &Shell, release: bool) -> anyhow::Result<()> {
    crate::ffi::build_dynamic_lib(sh, release)
}
