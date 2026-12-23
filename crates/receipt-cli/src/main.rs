//! `provaneo` reads and checks receipt/v1 records. It makes no network call, ever:
//! there is no HTTP client in the dependency tree, which is a property a reader can
//! confirm with `cargo tree` rather than take on trust.

use clap::{Parser, Subcommand};
use receipt_core::{anchor, keys, verify, Receipt};
use std::fs;
use std::process::ExitCode;

mod signing;

#[derive(Parser)]
#[command(
    name = "provaneo",
    about = "Read and check receipt/v1 records, offline.",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check a receipt: canonical form, signature, chain linkage, inclusion.
    Verify {
        receipt: String,
        /// The published trust root, which carries the signing keys and their epochs.
        #[arg(long)]
        trust_root: Option<String>,
        /// A chain segment covering this receipt: a JSON array, or one receipt a line.
        #[arg(long)]
        chain: Option<String>,
        /// The signed checkpoint the anchor names.
        #[arg(long)]
        checkpoint: Option<String>,
        /// Machine-readable output.
        #[arg(long)]
        json: bool,
    },
    /// Print the canonical bytes a signature is taken over.
    Canonicalize { receipt: String },
    /// Print the digest of the canonical form.
    Digest { receipt: String },
    /// Make a P-256 key pair for test data. Not for production keys.
    Keygen {
        #[arg(long)]
        key_id: String,
        #[arg(long, default_value = "key")]
        out: String,
    },
    /// Sign a receipt with a key made by keygen. For producing test vectors.
    Sign {
        receipt: String,
        #[arg(long)]
        private_key: String,
        #[arg(long)]
        key_id: String,
    },
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("provaneo: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    match Cli::parse().command {
        Command::Verify {
            receipt,
            trust_root,
            chain,
            checkpoint,
            json,
        } => {
            let r = read_receipt(&receipt)?;
            let root = trust_root.as_deref().map(read_trust_root).transpose()?;
            let segment = chain.as_deref().map(read_segment).transpose()?;
            let ckpt = checkpoint.as_deref().map(read_checkpoint).transpose()?;
            let report = verify::verify(&verify::Inputs {
                receipt: &r,
                trust_root: root.as_ref(),
                segment: segment.as_deref(),
                checkpoint: ckpt.as_ref(),
            });
            if json {
                println!("{}", as_json(&report));
            } else {
                print_report(&report);
            }
            Ok(if report.passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        Command::Canonicalize { receipt } => {
            let r = read_receipt(&receipt)?;
            println!(
                "{}",
                String::from_utf8(r.canonical()).map_err(|e| e.to_string())?
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Digest { receipt } => {
            println!("{}", read_receipt(&receipt)?.digest_prefixed());
            Ok(ExitCode::SUCCESS)
        }
        Command::Keygen { key_id, out } => {
            signing::keygen(&key_id, &out)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Sign {
            receipt,
            private_key,
            key_id,
        } => {
            let signed = signing::sign_file(&receipt, &private_key, &key_id)?;
            println!("{signed}");
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn read_receipt(path: &str) -> Result<Receipt, String> {
    Receipt::from_json(&read(path)?).map_err(|e| format!("{path}: {e}"))
}

fn read_trust_root(path: &str) -> Result<keys::TrustRoot, String> {
    keys::TrustRoot::from_json(&read(path)?).map_err(|e| format!("{path}: {e}"))
}

fn read_checkpoint(path: &str) -> Result<anchor::Checkpoint, String> {
    serde_json::from_str(&read(path)?).map_err(|e| format!("{path}: {e}"))
}

/// A segment is a JSON array of receipts, or one receipt a line. Both appear in the
/// wild: an export hands you the array, a log tail hands you the lines.
fn read_segment(path: &str) -> Result<Vec<Receipt>, String> {
    let text = read(path)?;
    if let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(&text) {
        return items
            .into_iter()
            .map(|v| Receipt::from_json(&v.to_string()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{path}: {e}"));
    }
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(Receipt::from_json)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{path}: {e}"))
}

/// The output format is part of the product. It names what was checked, in the order a
/// reader cares about, and then says plainly what it did not check.
fn print_report(report: &verify::Report) {
    const NAME: usize = 13;
    const VERDICT: usize = 16;
    const WIDTH: usize = 86;
    let indent = " ".repeat(NAME + VERDICT);
    println!("{:<NAME$}{}", "receipt_id", report.receipt_id);
    println!("{:<NAME$}{}", "digest", report.digest);
    for check in &report.checks {
        if check.notes.is_empty() {
            println!("{:<NAME$}{}", check.name, check.verdict);
            continue;
        }
        let last = check.notes.len() - 1;
        let mut lines: Vec<String> = Vec::new();
        for (i, note) in check.notes.iter().enumerate() {
            let text = format!("{note}{}", if i == last { ")" } else { "," });
            lines.extend(wrap(&text, WIDTH - indent.len() - 1));
        }
        for (i, line) in lines.iter().enumerate() {
            if i == 0 {
                println!("{:<NAME$}{:<VERDICT$}({line}", check.name, check.verdict);
            } else {
                println!("{indent} {line}");
            }
        }
    }
    println!();
    println!("This output states what was checked. It is not a statement that the");
    println!("recorded action was correct, permitted or compliant.");
}

/// Wraps on spaces only. A digest is one word and is never broken, because a reader
/// copies it out of the output.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().expect("at least one line");
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= width {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

fn as_json(report: &verify::Report) -> String {
    let checks: Vec<serde_json::Value> = report
        .checks
        .iter()
        .map(|c| {
            serde_json::json!({
                "check": c.name,
                "state": match c.state {
                    verify::State::Ok => "ok",
                    verify::State::NotChecked => "not_checked",
                    verify::State::Failed => "failed",
                },
                "verdict": c.verdict,
                "notes": c.notes,
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "receipt_id": report.receipt_id,
        "digest": report.digest,
        "checks": checks,
        "passed": report.passed(),
        "statement": "This output states what was checked. It is not a statement that the recorded action was correct, permitted or compliant.",
    }))
    .expect("report serialises")
}
