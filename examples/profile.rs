//! Sampling profiler workload for chain-if. Run with `--help` for inputs.
use chain_if::ChainIfExt;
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
  --repeats N                       Positive workload repetitions (default: 100000000)
  --take N                          Limit in the selected direction (default: unlimited)
  --needle N                        Value to find (required with any)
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
    repeats: u64,
    take: Option<usize>,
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
        repeats: 100_000_000,
        take: None,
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
            ("--repeats", _) => options.repeats = value.parse().map_err(|_| invalid())?,
            ("--take", _) => options.take = Some(value.parse().map_err(|_| invalid())?),
            ("--needle", _) => needle = Some(value.parse().map_err(|_| invalid())?),
            _ => return Err(invalid()),
        }
    }

    if options.repeats == 0 {
        return Err("--repeats must be positive".into());
    }
    match (options.operation, needle) {
        (Operation::Any(_), Some(value)) => options.operation = Operation::Any(value),
        (Operation::Any(_), None) => return Err("--op any requires --needle".into()),
        (_, Some(_)) => return Err("--needle requires --op any".into()),
        (_, None) => {}
    }
    Ok(options)
}

fn profile(options: &Options) -> Result<u64, String> {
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

    let checksum = match (options.either, options.lazy) {
        (false, false) => measure(options, input, |i| {
            (0..i.base_end).chain_if(i.condition, i.base_end..i.true_end)
        }),
        (false, true) => measure(options, input, |i| {
            (0..i.base_end).chain_if_lazy(i.condition, move || i.base_end..i.true_end)
        }),
        (true, false) => measure(options, input, |i| {
            (0..i.base_end).chain_if_else(
                i.condition,
                i.base_end..i.true_end,
                i.true_end..i.false_end,
            )
        }),
        (true, true) => measure(options, input, |i| {
            (0..i.base_end).chain_if_else_lazy(
                i.condition,
                move || i.base_end..i.true_end,
                move || i.true_end..i.false_end,
            )
        }),
    };
    Ok(checksum)
}

fn measure<I>(options: &Options, input: Input, make: impl Fn(Input) -> I) -> u64
where
    I: DoubleEndedIterator<Item = u64>,
{
    if options.reverse {
        measure_with_limit(options, input, |i| make(i).rev())
    } else {
        measure_with_limit(options, input, make)
    }
}

fn measure_with_limit<I>(options: &Options, input: Input, make: impl Fn(Input) -> I) -> u64
where
    I: Iterator<Item = u64>,
{
    match options.take {
        Some(limit) => measure_operation(options, input, |i| make(i).take(black_box(limit))),
        None => measure_operation(options, input, make),
    }
}

fn measure_operation<I>(options: &Options, input: Input, make: impl Fn(Input) -> I) -> u64
where
    I: Iterator<Item = u64>,
{
    match options.operation {
        Operation::Sum => run(options.repeats, input, make, Iterator::sum),
        Operation::Fold => run(options.repeats, input, make, |iter| {
            iter.fold(0, u64::wrapping_add)
        }),
        Operation::Any(needle) => run(options.repeats, input, make, |mut iter| {
            let needle = black_box(needle);
            u64::from(iter.any(|item| item == needle))
        }),
        Operation::For => run(options.repeats, input, make, |iter| {
            let mut sum = 0u64;
            for item in iter {
                sum = sum.wrapping_add(item);
            }
            sum
        }),
    }
}

// Keep the measured loop visible while allowing its pipeline to inline.
#[inline(never)]
fn run<I>(
    repeats: u64,
    input: Input,
    make: impl Fn(Input) -> I,
    consume: impl Fn(I) -> u64,
) -> u64 {
    let mut checksum = 0u64;
    for _ in 0..repeats {
        let value = consume(make(black_box(input)));
        checksum = checksum.wrapping_add(black_box(value));
    }
    checksum
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() == 1 && args[0] == "--help" {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }

    match parse_options(&args).and_then(|options| profile(&options)) {
        Ok(checksum) => {
            println!("checksum: {checksum}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}\nRun with --help for usage.");
            ExitCode::from(2)
        }
    }
}
