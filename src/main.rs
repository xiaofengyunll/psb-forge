use std::env;
use std::fs;
use std::process::ExitCode;

use psb_forge::metrics::parse_psb_file_measured;
use psb_forge::parser::{ParseError, ParseErrorCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            print_error(&error);
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), ParseError> {
    let args: Vec<String> = env::args().skip(1).collect();
    let cli = CliArgs::parse(&args)?;

    let measured = parse_psb_file_measured(&cli.input)?;
    let result = measured.result;
    let json = serde_json::to_string_pretty(&result).map_err(|source| {
        ParseError::new(
            ParseErrorCode::JsonSerializationFailed,
            "Output",
            0,
            format!("Failed to serialize parse result: {source}"),
        )
    })?;

    if let Some(output) = cli.output {
        fs::write(&output, format!("{json}\n")).map_err(|source| {
            ParseError::new(
                ParseErrorCode::OutputWriteFailed,
                "Output",
                0,
                format!("Failed to write output file {output}: {source}"),
            )
        })?;
    } else {
        println!("{json}");
    }

    if let Some(metrics_output) = cli.metrics_output {
        let metrics_json = serde_json::to_string_pretty(&measured.metrics).map_err(|source| {
            ParseError::new(
                ParseErrorCode::JsonSerializationFailed,
                "Output",
                0,
                format!("Failed to serialize parse metrics: {source}"),
            )
        })?;
        fs::write(&metrics_output, format!("{metrics_json}\n")).map_err(|source| {
            ParseError::new(
                ParseErrorCode::OutputWriteFailed,
                "Output",
                0,
                format!("Failed to write metrics output file {metrics_output}: {source}"),
            )
        })?;
    }

    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct CliArgs {
    input: String,
    output: Option<String>,
    metrics_output: Option<String>,
}

impl CliArgs {
    fn parse(args: &[String]) -> Result<Self, ParseError> {
        let args = match args.first().map(String::as_str) {
            Some("parse") => &args[1..],
            _ => args,
        };

        let mut input = None;
        let mut output = None;
        let mut metrics_output = None;
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "--input" => {
                    index += 1;
                    input = Some(take_option_value(args, index, "--input")?);
                }
                "--output" => {
                    index += 1;
                    output = Some(take_option_value(args, index, "--output")?);
                }
                "--metrics-output" => {
                    index += 1;
                    metrics_output = Some(take_option_value(args, index, "--metrics-output")?);
                }
                unknown => {
                    return Err(ParseError::new(
                        ParseErrorCode::InvalidCliArgument,
                        "Cli",
                        0,
                        format!("Unsupported argument: {unknown}"),
                    ));
                }
            }

            index += 1;
        }

        input
            .map(|input| Self {
                input,
                output,
                metrics_output,
            })
            .ok_or_else(|| {
                ParseError::new(
                    ParseErrorCode::InputArgumentMissing,
                    "Cli",
                    0,
                    "Missing required --input argument",
                )
            })
    }
}

fn take_option_value(args: &[String], index: usize, option: &str) -> Result<String, ParseError> {
    match args.get(index) {
        Some(value) if !value.starts_with("--") => Ok(value.clone()),
        _ => Err(ParseError::new(
            ParseErrorCode::CliArgumentValueMissing,
            "Cli",
            0,
            format!("Missing value for {option}"),
        )),
    }
}

fn print_error(error: &ParseError) {
    match serde_json::to_string_pretty(error) {
        Ok(json) => eprintln!("{json}"),
        Err(_) => eprintln!("{error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_arguments_with_parse_subcommand() {
        let args = vec![
            "parse".to_string(),
            "--input".to_string(),
            "input.psb".to_string(),
            "--output".to_string(),
            "result.json".to_string(),
            "--metrics-output".to_string(),
            "metrics.json".to_string(),
        ];

        let cli = CliArgs::parse(&args).expect("valid args should parse");

        assert_eq!("input.psb", cli.input);
        assert_eq!(Some("result.json".to_string()), cli.output);
        assert_eq!(Some("metrics.json".to_string()), cli.metrics_output);
    }

    #[test]
    fn missing_cli_input_value_returns_structured_error() {
        let args = vec!["parse".to_string(), "--input".to_string()];

        let error = CliArgs::parse(&args).expect_err("missing input value should fail");

        assert_eq!("CLI_ARGUMENT_VALUE_MISSING", error.code);
        assert_eq!("Cli", error.section);
    }
}
