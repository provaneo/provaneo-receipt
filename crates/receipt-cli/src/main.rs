//! `provaneo` reads and checks receipt/v1 records. It makes no network call, ever:
//! there is no HTTP client in the dependency tree, which is a property a reader can
//! confirm with `cargo tree` rather than take on trust.

use clap::{Parser, Subcommand};
use receipt_core::{anchor, keys, receipt, verify, Receipt};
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
        /// Required: verify will not report on a receipt whose signature it cannot check.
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
    /// Compare checkpoints for one log, and say whether they can all describe one history.
    ///
    /// A checkpoint is the one statement about a tenant's records that the tenant did
    /// not make. Two of them that disagree mean the records were rewritten after they
    /// were anchored, or that two histories were anchored under one name. This is the
    /// check that the holder of the signing key cannot pass by signing again.
    Checkpoints {
        /// Two or more checkpoint files. One is accepted and reports only its signature.
        #[arg(required = true)]
        checkpoints: Vec<String>,
        /// The published trust root, which carries the log's key.
        #[arg(long)]
        trust_root: Option<String>,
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
            // Without a trust root the signature line used to read "not checked" and
            // the command still exited 0. A person reading the output saw the truth; a
            // script that looked at the exit status was told the receipt had passed.
            // The chain and the inclusion proof are genuinely optional, and "not
            // checked" is an honest answer for them. The signature is not optional:
            // without it nothing here says who issued the record, so verify refuses
            // rather than returning a verdict it has not earned.
            let Some(trust_root) = trust_root else {
                eprintln!(
                    "provaneo: verify needs a trust root, and will not report on a receipt \
                     without one.\n\
                     \n\
                     A trust root is the published list of signing keys and the periods \
                     they were valid for.\n\
                     It is what turns \"this signature checks out\" into \"this record \
                     came from them\".\n\
                     \n\
                     There is one in every release archive, at vectors/trust-root.json, \
                     for the sample receipts.\n\
                     For your own records, the recorder writes one when you run \
                     `provaneo-recorder init`.\n\
                     \n\
                     Then: provaneo verify {receipt} --trust-root <file>\n\
                     \n\
                     To read a receipt without checking who signed it, `canonicalize` \
                     prints the bytes a\n\
                     signature is taken over and `digest` prints their SHA-256. Neither \
                     needs a trust root."
                );
                return Ok(ExitCode::from(3));
            };
            let r = read_receipt(&receipt)?;
            let root = Some(read_trust_root(&trust_root)?);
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
        Command::Checkpoints {
            checkpoints,
            trust_root,
            json,
        } => {
            let root = trust_root.as_deref().map(read_trust_root).transpose()?;
            let held: Vec<anchor::Checkpoint> = checkpoints
                .iter()
                .map(|p| read_checkpoint(p))
                .collect::<Result<_, _>>()?;
            let report = checkpoint_report(&held, root.as_ref());
            if json {
                println!("{}", checkpoints_as_json(&checkpoints, &held, &report));
            } else {
                print_checkpoints(&checkpoints, &held, &report);
            }
            Ok(if report.conflicts.is_empty() {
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

/// A file holding one receipt, written either way round.
///
/// The recorder writes `receipts.jsonl`, one receipt a line. `--chain` has always taken
/// that shape — `read_segment` says so in as many words — while the positional argument
/// did not, so pointing the reader at the file the recorder actually wrote failed with
/// `trailing characters at line 2 column 1`. That names the symptom and not the cause,
/// and no page in either repository said how to get a single receipt out of the file, so
/// the sentence this product rests on, that anyone can check a receipt offline, ended at
/// a parse error for anybody who had not already solved it.
///
/// A file holding ONE receipt now reads whichever way it is written. A file holding
/// several is still refused, deliberately: silently checking one of them and reporting on
/// it would answer a question the reader did not ask, and which one it picked would be
/// invisible in the output. The refusal says how many are there and what to do with them.
fn read_receipt(path: &str) -> Result<Receipt, String> {
    let text = read(path)?;
    match Receipt::from_json(&text) {
        Ok(receipt) => Ok(receipt),
        // Kept, and reported if the fallback finds nothing better: a file that is simply
        // malformed must still fail with the reason it is malformed.
        Err(as_one_document) => match receipt::parse_segment(&text) {
            Ok(mut receipts) if receipts.len() == 1 => Ok(receipts.remove(0)),
            Ok(receipts) if receipts.len() > 1 => Err(format!(
                "{path}: this holds {n} receipts, one a line, and verify checks one of \
                 them against the rest. Take the last one out, then check it with the \
                 whole file as its chain:\n\
                 \n    PowerShell:  Get-Content {path} -Tail 1 | \
                 Out-File -Encoding utf8 receipt.json\n\
                 \n    shell:       tail -n 1 {path} > receipt.json\n\
                 \nthen: provaneo verify receipt.json --trust-root trust-root.json \
                 --chain {path}",
                n = receipts.len()
            )),
            _ => Err(format!("{path}: {as_one_document}")),
        },
    }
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
    receipt::parse_segment(&read(path)?).map_err(|e| format!("{path}: {e}"))
}

/// What the comparison found: one line a checkpoint, then the disagreements.
struct CheckpointReport {
    /// For each checkpoint, in the order given: the word printed for its signature.
    signatures: Vec<String>,
    conflicts: Vec<anchor::Conflict>,
    gaps: Vec<anchor::Gap>,
}

fn checkpoint_report(
    held: &[anchor::Checkpoint],
    trust: Option<&keys::TrustRoot>,
) -> CheckpointReport {
    let signatures = held
        .iter()
        .map(|c| match trust.and_then(|t| t.log(&c.log)) {
            // Without the log's key there is nothing to check a checkpoint against, and
            // a comparison of two unchecked files says only that somebody wrote two files.
            None => "unchecked".to_string(),
            Some(entry) => {
                match keys::verify(
                    &anchor::signed_body(c),
                    &c.signature.value,
                    &entry.public_key,
                ) {
                    Ok(()) => "valid".to_string(),
                    Err(_) => "broken".to_string(),
                }
            }
        })
        .collect();
    CheckpointReport {
        signatures,
        conflicts: anchor::conflicts(held),
        gaps: anchor::gaps(held),
    }
}

fn print_checkpoints(paths: &[String], held: &[anchor::Checkpoint], report: &CheckpointReport) {
    // Named by file, not by checkpoint_id. Two files carrying one identifier is the case
    // this command exists for, and naming both of them `ckpt_00000000` would leave a
    // reader unable to tell which file to go and look at.
    let width = paths.iter().map(|p| p.chars().count()).max().unwrap_or(0) + 2;
    for ((path, c), signature) in paths.iter().zip(held).zip(&report.signatures) {
        println!(
            "{:<width$}{} sequence {} to {}, {} leaves, signature {}",
            path,
            c.log,
            verify::group(c.sequence_from),
            verify::group(c.sequence_to),
            verify::group(c.tree_size as i64),
            signature
        );
    }
    println!();
    for gap in &report.gaps {
        println!(
            "No checkpoint covers sequence {} to {}. A change to a receipt in that stretch",
            verify::group(gap.from),
            verify::group(gap.to)
        );
        println!("would not show here.");
        println!();
    }
    if report.conflicts.is_empty() {
        println!("These checkpoints can all describe one history.");
    } else {
        for conflict in &report.conflicts {
            for line in wrap(
                &format!(
                    "{} and {}: {}.",
                    named(paths, held, conflict.a),
                    named(paths, held, conflict.b),
                    conflict.reason
                ),
                74,
            ) {
                println!("{line}");
            }
        }
        println!();
        println!("One history cannot have two roots over one range. Either the records were");
        println!("changed after they were anchored, or two histories were anchored under one");
        println!("log name. Which of the two, and who did it, is not something these files say.");
    }
    println!();
    println!("This output states what was checked. It is not a statement that the");
    println!("recorded action was correct, permitted or compliant.");
}

/// The file a checkpoint came from, for a message a reader has to act on.
fn named(paths: &[String], held: &[anchor::Checkpoint], at: usize) -> String {
    format!("{} ({})", paths[at], held[at].checkpoint_id)
}

fn checkpoints_as_json(
    paths: &[String],
    held: &[anchor::Checkpoint],
    report: &CheckpointReport,
) -> String {
    let rows: Vec<serde_json::Value> = paths
        .iter()
        .zip(held)
        .zip(&report.signatures)
        .map(|((path, c), signature)| {
            serde_json::json!({
                "file": path,
                "checkpoint_id": c.checkpoint_id,
                "log": c.log,
                "root": c.root,
                "sequence_from": c.sequence_from,
                "sequence_to": c.sequence_to,
                "tree_size": c.tree_size,
                "timestamp": c.timestamp,
                "signature": signature,
            })
        })
        .collect();
    let conflicts: Vec<serde_json::Value> = report
        .conflicts
        .iter()
        .map(|c| {
            serde_json::json!({
                "a": paths[c.a],
                "b": paths[c.b],
                "a_checkpoint_id": held[c.a].checkpoint_id,
                "b_checkpoint_id": held[c.b].checkpoint_id,
                "reason": c.reason,
            })
        })
        .collect();
    let gaps: Vec<serde_json::Value> = report
        .gaps
        .iter()
        .map(|g| serde_json::json!({ "from": g.from, "to": g.to }))
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({
        "checkpoints": rows,
        "conflicts": conflicts,
        "uncovered": gaps,
        "one_history": report.conflicts.is_empty(),
        "statement": verify::STATEMENT,
    }))
    .expect("report serialises")
}

/// The output format is part of the product. It names what was checked, in the order a
/// reader cares about, and then says plainly what it did not check.
fn print_report(report: &verify::Report) {
    const NAME: usize = 13;
    // One wider than the longest verdict, so the opening bracket of the first note never
    // touches the verdict. `not yet anchored` is exactly 16 characters and used to collide.
    const VERDICT: usize = 17;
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
    serde_json::to_string_pretty(&verify::report_json(report)).expect("report serialises")
}
