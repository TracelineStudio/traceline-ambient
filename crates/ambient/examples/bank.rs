//! Builds our bank of sampled instruments from its recipe.
//!
//! ```text
//! cargo run -p traceline-score --release --features soundfont --example bank -- \
//!     crates/ambient/bank/recipe.txt
//! ```
//!
//! The sources are read from `--sources DIR` (by default
//! `target/ambient/bank-sources`, where the fetch script beside the recipe
//! puts them) and the bank is written to `--out FILE.sf2` (by default
//! `target/ambient/traceline-ambient.sf2`), with the licences and credits
//! of what is in it in a text file beside it.
//!
//! `--list FILE.sf2` shows the instruments of a SoundFont instead, with
//! their numbers: what a recipe can take from it.

use std::path::PathBuf;
use traceline_score::bank::{build, Bank, Recipe};
use traceline_score::SoundBank;

fn megabytes(bytes: usize) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut recipe: Option<PathBuf> = None;
    let mut sources = PathBuf::from("target/ambient/bank-sources");
    let mut out = PathBuf::from("target/ambient/traceline-ambient.sf2");

    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--sources" => sources = args.next().ok_or("--sources needs a folder")?.into(),
            "--out" => out = args.next().ok_or("--out needs a file")?.into(),
            "--list" => {
                let path = args.next().ok_or("--list needs a file")?;
                let bytes = std::fs::read(&path)?;
                let bank = Bank::read(&bytes).map_err(|error| format!("{path}: {error}"))?;
                println!("{path}: {} of recordings", megabytes(bank.weight()));
                for (program, bank, name) in bank.programs() {
                    println!("  {program:>3}  bank {bank:<3}  {name}");
                }
                return Ok(());
            }
            flag if flag.starts_with("--") => {
                return Err(format!(
                    "{flag}: usage: bank RECIPE [--sources DIR] [--out FILE.sf2], or bank --list FILE.sf2"
                )
                .into())
            }
            path => recipe = Some(path.into()),
        }
    }
    let recipe_path = recipe.ok_or("usage: bank RECIPE [--sources DIR] [--out FILE.sf2]")?;
    let recipe = Recipe::read(&recipe_path)?;

    println!(
        "« {} », from {} source(s) in {}",
        recipe.name,
        recipe.sources.len(),
        sources.display()
    );
    let built = build(&recipe, &sources)?;
    for line in &built.report {
        println!("  {line}");
    }
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(&out, &built.file)?;
    let notices = out.with_extension("notices.txt");
    std::fs::write(&notices, &built.notices)?;
    println!("{}: {}", out.display(), megabytes(built.file.len()));
    println!(
        "{}: the licences and credits that must travel with it",
        notices.display()
    );

    // The proof that it is a bank: the engine's own reader takes it.
    SoundBank::open(&out)?;
    println!("the engine reads it");
    Ok(())
}
