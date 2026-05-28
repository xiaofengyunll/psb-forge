//! Minimal Tauri command adapters.
//!
//! This module intentionally does not depend on `tauri` so the parser core can
//! be built and tested as a small Rust crate. In a Tauri application, expose
//! `parse_psb` by adding `#[tauri::command]` to this function or by wrapping it
//! with the same signature.

use crate::parser::{ParseErrorDto, ParseResult, parse_psb_file};

pub type TauriParsePsbResult = Result<ParseResult, ParseErrorDto>;

pub async fn parse_psb(input: String) -> TauriParsePsbResult {
    parse_psb_file(input).map_err(ParseErrorDto::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_psb_command_maps_parser_error_to_dto() {
        let error = block_on(parse_psb("fixtures/does-not-exist.psb".to_string()))
            .expect_err("missing input should map to DTO");

        assert_eq!("INPUT_FILE_MISSING", error.code);
        assert_eq!("Input", error.section);
        assert_eq!(0, error.offset);
        serde_json::to_string(&error).expect("DTO should serialize for Tauri IPC");
    }

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        let waker = std::task::Waker::noop();
        let mut context = std::task::Context::from_waker(waker);
        let mut future = std::pin::pin!(future);

        loop {
            match future.as_mut().poll(&mut context) {
                std::task::Poll::Ready(output) => return output,
                std::task::Poll::Pending => std::thread::yield_now(),
            }
        }
    }
}
