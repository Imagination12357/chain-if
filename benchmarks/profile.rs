//! Criterion benchmark for chain-if. Run with `--help` for inputs.
use chain_if::ChainIfExt;
use criterion::{BenchmarkId, Criterion};
use std::collections::HashSet;
use std::hint::black_box;
use std::process::ExitCode;

const HELP: &str = "\
Usage: profile [OPTIONS]

  --tail optional|either          Tail selection (default: optional)
  --init eager|lazy                Tail initialization (default: eager)
  --direction forward|reverse      Iteration direction (default: forward)
  --op sum|fold|any|for             Consumer (default: sum)
  --condition true|false            Tail condition (default: true)
  --base-len N                      Base range length (default: 8)
  --tail-len N                      Length of each candidate tail (default: 8)
  --take N                          Limit in the selected direction (default: unlimited)
  --needle N                        Value to find (required with any)
  --save-baseline NAME              Save measurements under NAME
  --baseline NAME                   Compare with NAME without overwriting it
  --help                            Show this help

The base starts at zero. The true tail starts at the end of the base,
and the false tail for either starts at the end of the true tail.
";

#[derive(Clone, Copy)]
enum Operation {
    Sum,
    Fold,
    Any(u64),
    For,
}

struct Options {
    either: bool,
    lazy: bool,
    reverse: bool,
    operation: Operation,
    condition: bool,
    base_len: u64,
    tail_len: u64,
    take: Option<usize>,
    save_baseline: Option<String>,
    baseline: Option<String>,
}

#[derive(Clone, Copy)]
struct Input {
    condition: bool,
    base_end: u64,
    true_end: u64,
    false_end: u64,
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        either: false,
        lazy: false,
        reverse: false,
        operation: Operation::Sum,
        condition: true,
        base_len: 8,
        tail_len: 8,
        take: None,
        save_baseline: None,
        baseline: None,
    };
    let mut needle = None;
    let mut seen = HashSet::new();
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        if !seen.insert(flag) {
            return Err(format!("duplicate flag: {flag}"));
        }
        let value = args
            .next()
            .ok_or_else(|| format!("missing value for {flag}"))?;
        let invalid = || format!("invalid argument {flag} {value}");
        match (flag.as_str(), value.as_str()) {
            ("--tail", "optional") => options.either = false,
            ("--tail", "either") => options.either = true,
            ("--init", "eager") => options.lazy = false,
            ("--init", "lazy") => options.lazy = true,
            ("--direction", "forward") => options.reverse = false,
            ("--direction", "reverse") => options.reverse = true,
            ("--op", "sum") => options.operation = Operation::Sum,
            ("--op", "fold") => options.operation = Operation::Fold,
            ("--op", "any") => options.operation = Operation::Any(0),
            ("--op", "for") => options.operation = Operation::For,
            ("--condition", "true") => options.condition = true,
            ("--condition", "false") => options.condition = false,
            ("--base-len", _) => options.base_len = value.parse().map_err(|_| invalid())?,
            ("--tail-len", _) => options.tail_len = value.parse().map_err(|_| invalid())?,
            ("--take", _) => options.take = Some(value.parse().map_err(|_| invalid())?),
            ("--needle", _) => needle = Some(value.parse().map_err(|_| invalid())?),
            ("--save-baseline", _) => options.save_baseline = Some(baseline_name(value)?),
            ("--baseline", _) => options.baseline = Some(baseline_name(value)?),
            _ => return Err(invalid()),
        }
    }

    if options.save_baseline.is_some() && options.baseline.is_some() {
        return Err("--save-baseline and --baseline are mutually exclusive".into());
    }
    match (options.operation, needle) {
        (Operation::Any(_), Some(value)) => options.operation = Operation::Any(value),
        (Operation::Any(_), None) => return Err("--op any requires --needle".into()),
        (_, Some(_)) => return Err("--needle requires --op any".into()),
        (_, None) => {}
    }
    Ok(options)
}

fn baseline_name(value: &str) -> Result<String, String> {
    if !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        Ok(value.into())
    } else {
        Err("baseline names must use letters, digits, hyphens, or underscores".into())
    }
}

fn profile(options: Options) -> Result<(), String> {
    let true_end = options
        .base_len
        .checked_add(options.tail_len)
        .ok_or("base and tail lengths overflow u64")?;
    let false_end = if options.either {
        true_end
            .checked_add(options.tail_len)
            .ok_or("base and both tail lengths overflow u64")?
    } else {
        true_end
    };
    let input = Input {
        condition: options.condition,
        base_end: options.base_len,
        true_end,
        false_end,
    };

    let mut criterion = Criterion::default().without_plots();
    if let Some(name) = &options.save_baseline {
        criterion = criterion.save_baseline(name.clone());
    }
    if let Some(name) = &options.baseline {
        criterion = criterion.retain_baseline(name.clone(), true);
    }

    match (options.either, options.lazy) {
        (false, false) => measure(&mut criterion, &options, input, |i| {
            (0..i.base_end).chain_if(i.condition, i.base_end..i.true_end)
        }),
        (false, true) => measure(&mut criterion, &options, input, |i| {
            (0..i.base_end).chain_if_lazy(i.condition, move || i.base_end..i.true_end)
        }),
        (true, false) => measure(&mut criterion, &options, input, |i| {
            (0..i.base_end).chain_if_else(
                i.condition,
                i.base_end..i.true_end,
                i.true_end..i.false_end,
            )
        }),
        (true, true) => measure(&mut criterion, &options, input, |i| {
            (0..i.base_end).chain_if_else_lazy(
                i.condition,
                move || i.base_end..i.true_end,
                move || i.true_end..i.false_end,
            )
        }),
    };
    criterion.final_summary();
    Ok(())
}

fn measure<I: DoubleEndedIterator<Item = u64>>(
    criterion: &mut Criterion,
    options: &Options,
    input: Input,
    make: impl Fn(Input) -> I,
) {
    if options.reverse {
        measure_with_limit(criterion, options, input, |i| make(i).rev());
    } else {
        measure_with_limit(criterion, options, input, make);
    }
}

fn measure_with_limit<I: Iterator<Item = u64>>(
    criterion: &mut Criterion,
    options: &Options,
    input: Input,
    make: impl Fn(Input) -> I,
) {
    match options.take {
        Some(limit) => {
            measure_operation(criterion, options, input, |i| {
                make(i).take(black_box(limit))
            });
        }
        None => measure_operation(criterion, options, input, make),
    }
}

fn measure_operation<I: Iterator<Item = u64>>(
    criterion: &mut Criterion,
    options: &Options,
    input: Input,
    make: impl Fn(Input) -> I,
) {
    let tail = if options.either { "either" } else { "optional" };
    let init = if options.lazy { "lazy" } else { "eager" };
    let direction = if options.reverse {
        "reverse"
    } else {
        "forward"
    };
    let take = options.take.map_or("all".to_owned(), |n| n.to_string());
    let parameters = format!(
        "condition={}-base={}-tail={}",
        options.condition, options.base_len, options.tail_len
    );
    let mut group = criterion.benchmark_group(format!("{tail}-{init}-{direction}"));
    match options.operation {
        Operation::Sum => {
            let id = BenchmarkId::new(format!("sum-take={take}"), parameters);
            group.bench_function(id, |b| b.iter(|| make(black_box(input)).sum::<u64>()));
        }
        Operation::Fold => {
            let id = BenchmarkId::new(format!("fold-take={take}"), parameters);
            group.bench_function(id, |b| {
                b.iter(|| make(black_box(input)).fold(0, u64::wrapping_add));
            });
        }
        Operation::Any(needle) => {
            let id = BenchmarkId::new(format!("any-take={take}-needle={needle}"), parameters);
            group.bench_function(id, |b| {
                b.iter(|| {
                    let needle = black_box(needle);
                    make(black_box(input)).any(|item| item == needle)
                });
            });
        }
        Operation::For => {
            let id = BenchmarkId::new(format!("for-take={take}"), parameters);
            group.bench_function(id, |b| {
                b.iter(|| {
                    let mut sum = 0u64;
                    for item in make(black_box(input)) {
                        sum = sum.wrapping_add(item);
                    }
                    sum
                });
            });
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() == 1 && args[0] == "--help" {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }

    match parse_options(&args).and_then(profile) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}\nRun with --help for usage.");
            ExitCode::from(2)
        }
    }
}
