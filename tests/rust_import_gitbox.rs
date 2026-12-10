// SPDX-License-Identifier: GPL-3.0-only
// Gitbox ac2fcf9 src/parquet_export.rs
fn document_failure_category(error: &str) -> &'static str {
    if error.contains("unavailable") || error.contains("outside the sandboxed system runtime") {
        "missing_tool"
    } else if error.contains("timeout") {
        "timeout"
    } else if error.contains("workspace limit") {
        "workspace_limit"
    } else if error.contains("output limit") || error.contains("text limit") {
        "output_limit"
    } else if error.contains("no useful plaintext")
        || error.contains("did not produce plaintext")
        || error.contains("not UTF-8")
    {
        "no_useful_text"
    } else if error.contains("converter exited") {
        "converter_error"
    } else {
        "extraction_error"
    }
}
