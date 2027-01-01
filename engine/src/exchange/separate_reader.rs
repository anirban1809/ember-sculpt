//! Reads a file with Assimp, in a program of its own.
//!
//! Assimp is written in C++, and some files make it crash. A crash can't be
//! caught, and would close the app and lose unsaved work. So the app starts a
//! second copy of itself, which only reads the file and passes the model back as
//! Ember Model text. If that copy crashes, the app carries on and says so.

use super::{assimp, without_crashing};
use crate::document::Document;
use crate::files;
use std::io::Write;
use std::process::Command;

/// Tells the second copy of the app what to do. The file's path comes after it.
const READ_ARGUMENT: &str = "--read-model";

/// What the second copy returns. Any other number means that it crashed.
const SUCCEEDED: i32 = 0;
const REFUSED: i32 = 1;

/// Starts the program, and waits for the model that it reads.
pub fn read(program: &str, path: &str) -> Result<Document, String> {
    let output = Command::new(program)
        .args([READ_ARGUMENT, path])
        .output()
        .map_err(|problem| format!("the reader didn't start: {problem}"))?;
    match output.status.code() {
        Some(SUCCEEDED) => files::read_ember(&String::from_utf8_lossy(&output.stdout)),
        Some(REFUSED) => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
        _ => Err(assimp::explain(path, "it is damaged, or uses something that isn't supported.".to_string())),
    }
}

/// The work of the second copy. Returns the number it must end with.
pub fn answer(path: &str) -> i32 {
    let result = without_crashing(|| assimp::read(path)).and_then(|document| {
        let text = files::write_ember(&document);
        std::io::stdout().write_all(text.as_bytes()).map_err(|problem| problem.to_string())
    });
    match result {
        Ok(()) => SUCCEEDED,
        Err(problem) => {
            eprintln!("{problem}");
            REFUSED
        }
    }
}
