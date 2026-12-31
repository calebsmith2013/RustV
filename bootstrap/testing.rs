// SPDX-License-Identifier: GPL-3.0-only
//! Discover RustV cases without executing the application. Compile once, then
//! isolate each case in a fresh process so one failure cannot stop the suite.
use super::{benchmark, launch, test_coverage, test_time, tokens, workspace, Result, TestHarness};
use std::collections::BTreeMap;
use std::ffi::OsString;
#[cfg(not(rv_scanner))]
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const USAGE: &str =
    "usage: rustv test [--workspace [--package NAME]] [PROJECT | SOURCE...] [--filter TEXT] [--list] [--virtual-time] [--record-time FILE | --replay-time FILE [--repeat N]] [--coverage] [--coverage-by-test] [--lcov FILE] [--min-coverage PERCENT] [--min-branch-coverage PERCENT] [--bench [--iterations N]]";

#[cfg(rv_scanner)]
pub(super) use super::scanner::rv_SuiteCase as Case;

#[cfg(not(rv_scanner))]
pub(super) struct Case {
    location: String,
    boolean: bool,
    symbol: String,
}

// Reuse the same token stream for discovery and the preview's fixture list.
pub(super) fn discover(
    file: &Path,
    source: &str,
    prefix: &str,
    cases: &mut BTreeMap<String, Case>,
) -> Result<Vec<String>> {
    let mut starts = vec![];
    let words = tokens(source, &mut starts).map_err(|e| format!("{}: {e}", file.display()))?;
    #[cfg(rv_scanner)]
    {
        *cases = super::scanner::rv_discover_cases(
            file.display().to_string(), prefix.into(), words.len() as u64,
            |i| words[i as usize].as_bytes().first().map_or(256, |&c| u64::from(c)),
            |i| words[i as usize].clone(),
            |i| starts[i as usize] as u64,
            |i| u64::from(source.as_bytes()[i as usize]),
            std::mem::take(cases).into(),
        )?.into_map();
    }
    #[cfg(not(rv_scanner))]
    discover_seed(file, source, prefix, cases, &words, &starts)?;
    Ok(words)
}

#[cfg(not(rv_scanner))]
fn discover_seed(
    file: &Path, source: &str, prefix: &str, cases: &mut BTreeMap<String, Case>,
    words: &[String], starts: &[usize],
) -> Result<()> {
    let namespace = match words {
        [keyword, module, end, ..]
            if keyword == "module"
                && end == ";"
                && module
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_') =>
        {
            module.as_str()
        }
        _ => "",
    };
    let mut depth = 0usize;
    for (i, word) in words.iter().enumerate() {
        match word.as_str() {
            "{" | "(" | "[" => depth += 1,
            "}" | ")" | "]" => depth = depth.saturating_sub(1),
            "fn" if depth == 0 => {
                let Some(name) = words.get(i + 1).filter(|s| s.starts_with(prefix)) else {
                    continue;
                };
                let line = source[..starts[i]].bytes().filter(|&b| b == b'\n').count() + 1;
                let location = format!("{}:{line}", file.display());
                if !name.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric())
                    || !words[i + 2..].starts_with(&["(".into(), ")".into()])
                {
                    return Err(format!(
                        "{location}: expected fn {name}() without parameters"
                    ));
                }
                let boolean = words[i + 4..].starts_with(&["-".into(), ">".into(), "bool".into()]);
                let symbol = super::modules::symbol(namespace, name);
                let name = if namespace.is_empty() {
                    name.to_owned()
                } else {
                    format!("{namespace}.{name}")
                };
                if let Some(prior) = cases.get(&name) {
                    return Err(format!(
                        "{location}: duplicate {name}, first declared at {}",
                        prior.location
                    ));
                }
                cases.insert(
                    name,
                    Case {
                        location,
                        boolean,
                        symbol,
                    },
                );
            }
            _ => (),
        }
    }
    Ok(())
}

#[cfg(rv_scanner)]
pub(super) use super::source_sites::with_assertion_sites as with_sites;

#[cfg(not(rv_scanner))]
pub(super) fn with_sites(
    mut items: String,
    input: &Path,
    source: &str,
    starts: &[usize],
    sites: Vec<usize>,
) -> String {
    let locations = super::source_sites::positions(source, starts, sites);
    // Use Rust string literals even for filenames containing quotes, paths
    // with backslashes, or text that looks like a format argument.
    items.push_str("\nconst __RUSTV_TEST_SITES: &[&str] = &[\n");
    for (line, column) in locations {
        let site = format!("{}:{line}:{column}", input.display());
        writeln!(items, "{site:?},").unwrap();
    }
    items.push_str("];\n");
    items
}

#[cfg(rv_scanner)]
fn harness(
    cases: &BTreeMap<String, Case>,
    iterations: Option<u64>,
    coverage: bool,
    samples: Option<usize>,
    virtual_time: bool,
) -> String {
    let mut cases = cases.iter();
    super::scanner::rv_case_harness(
        include_str!("test_assertions.rs").into(), iterations,
        coverage.then(|| test_coverage::HITS.into()),
        samples.map(|n| (n as u64, benchmark::RESULT.into())), virtual_time,
        || cases.next().map(|(name, case)| (name.clone(), case.p_symbol.clone(), case.p_boolean)),
    )
}

#[cfg(not(rv_scanner))]
fn harness(
    cases: &BTreeMap<String, Case>,
    iterations: Option<u64>,
    coverage: bool,
    samples: Option<usize>,
    virtual_time: bool,
) -> String {
    let mut code = String::from(include_str!("test_assertions.rs"));
    code.push_str(
        r#"
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;
    let _trace = rustv_std::trace::start();
    __rustv_assertion_diagnostics();
"#,
    );
    if coverage {
        writeln!(
            code,
            "let _hits = __RustvHits(std::env::var_os({:?}).unwrap().into());",
            test_coverage::HITS
        )
        .unwrap();
    }
    code.push_str(
        r#"
    let name = std::env::var("RUSTV_TEST_CASE").unwrap_or_default();
"#,
    );
    code.push_str(if virtual_time {
        "rustv_std::test_clock::run(Box::pin(async move {\n"
    } else {
        "run_app(Box::pin(async move {\n"
    });
    if let Some(samples) = samples {
        writeln!(
            code,
            "let mut timings = String::new(); for _ in 0..{samples} {{"
        )
        .unwrap();
    }
    code.push_str("let start = std::time::Instant::now();\n");
    let count = iterations.unwrap_or(1);
    writeln!(
        code,
        "for _ in 0..{count}u64 {{ let status = match name.as_str() {{"
    )
    .unwrap();
    // Names are validated ASCII identifiers. No user strings or paths are
    // spliced into the generated source.
    for (name, case) in cases {
        let symbol = &case.symbol;
        if case.boolean {
            writeln!(code, "{name:?} => if rv_{symbol}().await {{ ExitCode::SUCCESS }} else {{ eprintln!(\"returned false\"); ExitCode::FAILURE }},").unwrap();
        } else {
            writeln!(code, "{name:?} => rv_{symbol}().await.exit_status(),").unwrap();
        }
    }
    code.push_str("_ => return ExitCode::FAILURE, }; if std::hint::black_box(status) != ExitCode::SUCCESS { return status; } }\n");
    if samples.is_some() {
        code.push_str(
            r#"
            let elapsed = start.elapsed().as_nanos();
            timings.push_str(&elapsed.to_string());
            timings.push('\n');
        }
"#,
        );
        writeln!(code, "std::fs::write(std::env::var_os({:?}).unwrap(), timings).expect(\"cannot save benchmark sample\");", benchmark::RESULT).unwrap();
    } else if iterations.is_some() {
        writeln!(code, "println!(\"{{}}: {{}} ns/iteration ({count} iterations)\", name, start.elapsed().as_nanos() / {count});").unwrap();
    }
    code.push_str("ExitCode::SUCCESS\n}))\n}\n");
    code
}

pub(super) fn run(args: &[OsString], direct: bool) -> Result<()> {
    let usage = if direct { benchmark::USAGE } else { USAGE };
    let mut args = args.to_owned();
    let options = direct
        .then(|| benchmark::Options::parse(&mut args))
        .transpose()?;
    let time = test_time::Plan::parse(&mut args)?;
    let filter = launch::option(&mut args, "--filter")?
        .map(OsString::into_string)
        .transpose()
        .map_err(|_| "expected a UTF-8 test name")?;
    let count = launch::option(&mut args, "--iterations")?;
    let lcov = launch::option(&mut args, "--lcov")?;
    let minimum = launch::option(&mut args, "--min-coverage")?;
    let branch_minimum = launch::option(&mut args, "--min-branch-coverage")?;
    #[cfg(rv_scanner)]
    let (paths, list, history, bench, measure, by_test, iterations) = {
        let flags = args.iter().map(|arg| arg.to_str().unwrap_or("").to_owned()).collect();
        let Some(plan) = super::scanner::rv_case_options(
            super::scanner::RvList::new(flags), usage.into(), direct,
            options.as_ref().is_some_and(|o| o.configured()), filter.is_some(),
            time.enabled, time.traced(),
            lcov.is_some() || minimum.is_some() || branch_minimum.is_some(),
            count.map(|arg| arg.into_string().unwrap_or_default()),
        )? else {
            println!("{usage}");
            return Ok(());
        };
        let paths: Vec<_> = plan.p_paths.into_vec().into_iter()
            .map(|i| args[i as usize].clone()).collect();
        (paths, plan.p_listing, plan.p_history, plan.p_bench, plan.p_measure,
         plan.p_by_test, plan.p_iterations)
    };
    #[cfg(not(rv_scanner))]
    let (paths, list, history, bench, measure, by_test, iterations) = {
        let mut history = false;
        let (mut list, mut bench, mut measure) = (false, direct, false);
        let mut by_test = false;
        let mut paths = vec![];
        for arg in args {
            match arg.to_str() {
                Some("--locked") => paths.push(arg),
                Some("--workspace" | "--package") if !direct => paths.push(arg),
                Some("--list") if !list => list = true,
                Some("--history") if direct && !history => history = true,
                Some("--coverage") if !measure => measure = true,
                Some("--coverage-by-test") if !by_test => by_test = true,
                Some("--bench") if !bench => bench = true,
                Some("--help" | "-h") => {
                    println!("{usage}");
                    return Ok(());
                }
                Some(s) if s.starts_with('-') => return Err(usage.into()),
                _ => paths.push(arg),
            }
        }
        if time.enabled && (bench || list) {
            return Err("virtual time requires running tests".into());
        }
        if time.traced() && workspace::Group::requested(&paths) {
            return Err("choose a single project to record or replay time".into());
        }
        measure |= by_test || lcov.is_some() || minimum.is_some() || branch_minimum.is_some();
        if measure && (list || bench) {
            return Err("coverage cannot be combined with --list or --bench".into());
        }
        if direct
            && (history || list)
            && (count.is_some()
                || options.as_ref().is_some_and(|o| o.configured())
                || history && (list || filter.is_some()))
        {
            return Err("use --history or --list separately from benchmark measurements".into());
        }
        let iterations = match count {
            Some(arg) if bench => Some(
                arg.to_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|n| (1..=10_000_000).contains(n))
                    .ok_or("choose 1 to 10000000 iterations")?,
            ),
            Some(_) => return Err("--iterations needs --bench".into()),
            None => (bench && !direct).then_some(100),
        };
        (paths, list, history, bench, measure, by_test, iterations)
    };
    let request = Request {
        time,
        direct,
        history,
        filter,
        list,
        bench,
        measure,
        by_test,
        lcov,
        minimum,
        branch_minimum,
        iterations,
    };
    if workspace::Group::requested(&paths) {
        let group = workspace::Group::load(&paths)?;
        let mut combined = if measure {
            let files: Vec<_> = group
                .projects
                .iter()
                .flat_map(|p| p.files.iter().cloned())
                .collect();
            Some(test_coverage::Coverage::new(
                &files,
                0,
                request.lcov.clone(),
                request.minimum.clone(),
                request.branch_minimum.clone(),
            )?)
        } else {
            None
        };
        let mut visit = |project: &workspace::Project| {
            let checked = match group.test_inputs(project) {
                Ok(checked) => checked,
                Err(issue) => return (Err(issue), false),
            };
            if let Some(report) = &mut combined {
                report.complete = false;
            }
            let cases = suite(
                &request,
                None,
                Some(checked.as_ref().unwrap_or(project)),
                &[],
                combined.as_mut(),
            );
            (cases, combined.as_ref().is_none_or(|report| report.complete))
        };
        #[cfg(rv_scanner)]
        let (publish, result) = super::scanner::rv_case_workspace(
            group.projects.len() as u64, list, request.filter.clone(),
            |i| group.projects[i as usize].name.clone(),
            |i| {
                let (cases, complete) = visit(&group.projects[i as usize]);
                (cases.map(|n| n as u64), complete)
            },
            |line| eprintln!("{line}"), |s| format!("{s:?}"),
        );
        #[cfg(not(rv_scanner))]
        let (publish, result) = {
            let mut complete = true;
            let mut matched = 0;
            let result = group.each(if list { "Listing" } else { "Testing" }, |project| {
                let (cases, collected) = visit(project);
                if cases.is_err() && !collected {
                    complete = false;
                }
                matched += cases?;
                Ok(())
            });
            let publish = complete && (matched > 0 || result.is_err());
            (publish, result.and_then(|_| matches_filter(matched, request.filter.as_deref())))
        };
        if let Some(report) = combined.filter(|_| publish) {
            report.report(&group.root)?;
        }
        return result;
    }
    if paths.iter().any(|arg| arg == "--package") {
        return Err("--package needs --workspace".into());
    }
    let project = workspace::resolve(&paths)?;
    let matched = suite(&request, options, project.as_ref(), &paths, None)?;
    #[cfg(rv_scanner)]
    return super::scanner::rv_case_matches(matched as u64, request.filter, |s| format!("{s:?}"));
    #[cfg(not(rv_scanner))]
    matches_filter(matched, request.filter.as_deref())
}

#[cfg(not(rv_scanner))]
fn matches_filter(count: usize, filter: Option<&str>) -> Result<()> {
    if let Some(text) = filter.filter(|_| count == 0) {
        return Err(format!("no cases matched {text:?}"));
    }
    Ok(())
}

struct Request {
    time: test_time::Plan,
    direct: bool,
    history: bool,
    filter: Option<String>,
    list: bool,
    bench: bool,
    measure: bool,
    by_test: bool,
    lcov: Option<OsString>,
    minimum: Option<OsString>,
    branch_minimum: Option<OsString>,
    iterations: Option<u64>,
}

fn suite(
    request: &Request,
    options: Option<benchmark::Options>,
    project: Option<&workspace::Project>,
    paths: &[OsString],
    combined: Option<&mut test_coverage::Coverage>,
) -> Result<usize> {
    let Request {
        direct,
        history,
        list,
        bench,
        measure,
        mut iterations,
        ..
    } = *request;
    let (mut files, root, owned, production) = if let Some(p) = project {
        let tests = p.tests()?;
        let mut files = p.files.clone();
        files.splice(p.owned..p.owned, tests.iter().cloned());
        (files, p.root.clone(), p.owned + tests.len(), p.owned)
    } else {
        let n = paths.len();
        (
            paths.iter().map(PathBuf::from).collect(),
            PathBuf::from("."),
            n,
            n,
        )
    };
    if history {
        return benchmark::history(&root).map(|_| 0);
    }
    let mut cases = BTreeMap::new();
    for file in &files[..owned] {
        if file.extension().is_none_or(|ext| ext != "rv") {
            return Err(format!("expected a RustV source, got {}", file.display()));
        }
        let source = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        discover(
            file,
            &source,
            if bench { "bench_" } else { "test_" },
            &mut cases,
        )?;
    }
    #[cfg(rv_scanner)]
    let cases = {
        let (selected, execute) = super::scanner::rv_case_selection(
            cases.into(), request.filter.clone(), list, options.is_some(), measure,
            |line| println!("{line}"),
        )?;
        if !execute { return Ok(selected.as_map().len()); }
        selected.into_map()
    };
    #[cfg(not(rv_scanner))]
    {
        if let Some(text) = &request.filter {
            cases.retain(|name, _| name.contains(text));
        }
        if list || (request.filter.is_some() && cases.is_empty()) {
            for (name, case) in &cases {
                println!("{name}  {}", case.location);
            }
            return Ok(cases.len());
        }
    }
    let mut measurements = if let Some(options) = options {
        #[cfg(not(rv_scanner))]
        if cases.is_empty() {
            return Err("no bench_ functions found".into());
        }
        let plan = options.plan(&root, iterations, cases.keys())?;
        iterations = Some(plan.iterations());
        Some(plan)
    } else {
        None
    };
    let coverage = if measure {
        #[cfg(not(rv_scanner))]
        if cases.is_empty() {
            return Err("coverage needs at least one test".into());
        }
        Some(test_coverage::Coverage::new(
            &files,
            production,
            request.lcov.clone(),
            request.minimum.clone(),
            request.branch_minimum.clone(),
        )?)
    } else {
        None
    };
    let scratch = launch::Work::new(&std::env::temp_dir())?;
    let program = scratch
        .0
        .join(format!("suite{}", std::env::consts::EXE_SUFFIX));
    let mut build = vec![OsString::from("build")];
    if bench {
        build.push("-O".into());
    }
    build.extend(files.drain(..).map(PathBuf::into_os_string));
    build.push("-o".into());
    build.push(program.clone().into());
    let mut runner = TestHarness {
        ownership: project.map(|p| p.packages.clone()).unwrap_or_default(),
        code: harness(
            &cases,
            iterations,
            measure,
            measurements.as_ref().map(|p| p.samples()),
            request.time.enabled,
        ),
        coverage,
    };
    super::run_args(build, Some(&mut runner))?;
    #[cfg(rv_scanner)]
    println!("{}", super::scanner::rv_case_heading(cases.len() as u64, bench));
    #[cfg(not(rv_scanner))]
    {
        let kind = if bench { "benchmark" } else { "test" };
        let plural = if cases.len() == 1 { "" } else { "s" };
        println!("Running {} {kind}{plural}", cases.len());
    }
    let start = Instant::now();
    let mut clock = request.time.start()?;
    let mut remaining = cases.iter();
    let mut launch = |index: usize| -> Result<_> {
        let (name, case) = remaining.next().ok_or("missing test case")?;
        let mut command = Command::new(&program);
        command.current_dir(&root).env("RUSTV_TEST_CASE", name);
        let hits = scratch.0.join(format!("hits-{index}"));
        if measure {
            command.env(test_coverage::HITS, &hits);
        }
        if direct {
            command.env(benchmark::RESULT, scratch.0.join(format!("times-{index}")));
        }
        let status = clock.run(&mut command, name, &scratch.0, index)?;
        let issue = runner.coverage.as_mut().and_then(|coverage| {
            let trace = request.by_test.then_some((name.as_str(), root.as_path()));
            let result = coverage.collect(&hits, trace);
            let _ = fs::remove_file(&hits);
            result.err()
        });
        #[cfg(rv_scanner)]
        let location = &case.p_location;
        #[cfg(not(rv_scanner))]
        let location = &case.location;
        Ok((name, location, status, issue))
    };
    #[cfg(rv_scanner)]
    let failed = super::scanner::rv_case_sequence(
        cases.len() as u64, bench, measurements.is_some(),
        |index| {
            let (name, location, status, issue) = launch(index as usize)?;
            Ok((name.clone(), location.clone(), (!status.success()).then(|| status.to_string()), issue))
        },
        |name, index| measurements.as_mut().ok_or("missing benchmark plan")?
            .record(&name, &scratch.0.join(format!("times-{index}"))),
        |error, line| if error { eprintln!("{line}"); } else { println!("{line}"); },
        || format!("{:.2}", start.elapsed().as_secs_f64()),
    )?;
    #[cfg(not(rv_scanner))]
    let failed = {
        let mut failed = 0;
        let mut incomplete = None;
        for index in 0..cases.len() {
            let (name, location, status, issue) = launch(index)?;
            if let Some(error) = issue {
                incomplete.get_or_insert(format!("{name}: {error}"));
            }
            if status.success() {
                if let Some(plan) = &mut measurements {
                    plan.record(name, &scratch.0.join(format!("times-{index}")))?;
                } else if !bench {
                    println!("ok  {name}");
                }
            } else {
                failed += 1;
                eprintln!("FAILED  {name} (defined at {location}, {status})");
            }
        }
        println!("{} passed, {failed} failed in {:.2}s", cases.len() - failed, start.elapsed().as_secs_f64());
        if let Some(reason) = incomplete {
            return Err(format!("incomplete coverage: {reason}"));
        }
        failed
    };
    let mut combined = combined;
    let mut publish = || -> Result<()> {
        if let Some(coverage) = runner.coverage.take() {
            if let Some(all) = combined.take() {
                all.merge(coverage)?;
                all.complete = true;
            } else {
                coverage.report(&root)?;
            }
        }
        Ok(())
    };
    #[cfg(rv_scanner)]
    super::scanner::rv_case_publish(failed, direct, &mut publish, || {
        measurements.take().map_or(Ok(()), |plan| plan.finish(&root))
    })?;
    #[cfg(not(rv_scanner))]
    {
        publish()?;
        if failed > 0 {
            return Err(if direct { "benchmark suite failed" } else { "test suite failed" }.into());
        }
        if let Some(plan) = measurements {
            plan.finish(&root)?;
        }
    }
    Ok(cases.len())
}
