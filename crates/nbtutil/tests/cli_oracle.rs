//! Tests de integración **CLI** contra el oráculo Wine: `nbtutil` (port) vs
//! `NBTExplorer-2.8.0/NBTUtil.exe` (wine 11.23).
//!
//! Gate duro de paridad de la Fase 2: mismo stdout (normalizado CRLF→LF),
//! mismo exit code, y para los casos de mutación, **bytes** del fichero
//! escrito (`--json`) y del write-back (`Root.Save()` tras cada nodo).
//!
//! Tres tests:
//! 1. [`cli_readonly_cases`] — ~30 casos de solo lectura sobre un stage
//!    compartido (help/usage, NDesk edge cases, print/printtree, paths con
//!    espacios/corchetes, NRE/ArgumentException de NDesk).
//! 2. [`cli_mutation_cases`] — setvalue/setlist/json: stage propio por caso
//!    (el wine side muta) + comparación de write-back.
//! 3. [`cli_corpus_sweep`] — printtree + json sobre **todos** los
//!    `.dat`/`.nbt` del corpus.
//!
//! Particularidades del oráculo (verificadas con probes, ver PLAN.md):
//! - **Path relativo obligatorio** (`Path.GetPathRoot` absoluto → `\` → 0
//!   nodos); CWD = stage dir (LANG=C → cultura invariante).
//! - **`Root.Save()` tras cada nodo** → hasta `--printtree` reescribe →
//!   corpus inmutable exige staging (regla Fase 0).
//! - **NRE shipped** (`dataNode as Tag*DataNode` sin null-check) y
//!   `OptionValues[0]` out of range → wine: stdout termina, traza a stderr,
//!   **exit 1**. Rust: `panic!` + `catch_unwind` → exit 1 (stderr no se
//!   compara: la traza .NET y el panic de Rust difieren por diseño).
//! - Wine emite CRLF; Rust LF → se normaliza el lado wine.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Raíz del repo (desde `crates/nbtutil/tests/cli_oracle.rs`).
fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().parent().unwrap().to_path_buf()
}

fn corpus_dir() -> PathBuf {
    repo_root().join("analysis/corpus")
}

fn nbtutil_exe() -> PathBuf {
    repo_root().join("NBTExplorer-2.8.0/NBTUtil.exe")
}

fn wine_available() -> bool {
    Command::new("wine")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Resultado de una ejecución (stdout normalizado + exit code).
#[derive(Debug)]
struct Run {
    stdout: String,
    code: Option<i32>,
}

/// La status line `/path: OK` arranca en el **basename del CWD**
/// (`NodePath` de la raíz = `DirectoryDataNode(CWD)`), y los dos lados del
/// stage se llaman `wine`/`rust` → se normaliza el prefijo a `/stage/`.
fn normalize_stage(stdout: &str, side: &str) -> String {
    let prefix = format!("/{side}/");
    stdout
        .lines()
        .map(|l| l.replacen(&prefix, "/stage/", 1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `NBTUtil.exe` vía wine, CWD = `dir`, LANG=C, CRLF→LF.
fn run_wine(dir: &Path, args: &[&str]) -> Run {
    let output = Command::new("wine")
        .arg(nbtutil_exe())
        .args(args)
        .current_dir(dir)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .output()
        .expect("wine no disponible");
    Run {
        stdout: normalize_stage(
            &String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
            "wine",
        ),
        code: output.status.code(),
    }
}

/// `nbtutil` (port) con CWD = `dir`.
fn run_rust(dir: &Path, args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_nbtutil"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("nbtutil");
    Run {
        stdout: normalize_stage(&String::from_utf8_lossy(&output.stdout), "rust"),
        code: output.status.code(),
    }
}

/// Stage doble: copia `files` (del corpus) a
/// `/tmp/opencode/nbt-cli-<name>/{wine,rust}/<rel>` preservando estructura.
/// Devuelve `(wine_dir, rust_dir)`.
fn stage_pair(files: &[PathBuf], name: &str) -> (PathBuf, PathBuf) {
    let base = PathBuf::from("/tmp/opencode").join(format!("nbt-cli-{name}"));
    let _ = std::fs::remove_dir_all(&base);
    let (wine_dir, rust_dir) = (base.join("wine"), base.join("rust"));
    std::fs::create_dir_all(&wine_dir).unwrap();
    std::fs::create_dir_all(&rust_dir).unwrap();
    for path in files {
        let rel = path.strip_prefix(corpus_dir()).unwrap();
        for side in [&wine_dir, &rust_dir] {
            let dst = side.join(rel);
            std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
            std::fs::copy(path, &dst).unwrap();
        }
    }
    (wine_dir, rust_dir)
}

/// Bytes de un fichero para comparar: si es gzip (magic `1f8b`), **MTIME
/// (bytes 4-7) → 0** — es el timestamp de la escritura (Mono y flate2
/// parchean el tiempo actual; wine y rust se ejecutan segundos apartados).
/// El resto (XFL, OS, deflate, trailer) es byte-idéntico por diseño
/// (zlib C level 9 en ambos lados).
fn read_file_norm(path: &Path) -> Vec<u8> {
    let mut b = std::fs::read(path).unwrap_or_default();
    if b.len() >= 10 && b[0] == 0x1f && b[1] == 0x8b {
        b[4..8].copy_from_slice(&[0; 4]);
    }
    b
}

/// Compara un caso: stdout + exit code + `check_files` (bytes con MTIME
/// normalizado, relativos al stage). Devuelve la lista de fallos (vacía =
/// paridad).
fn compare_case(
    label: &str,
    wine_dir: &Path,
    rust_dir: &Path,
    args: &[&str],
    check_files: &[&str],
) -> Vec<String> {
    let w = run_wine(wine_dir, args);
    let r = run_rust(rust_dir, args);
    let mut fails = Vec::new();

    if w.stdout != r.stdout {
        let (wl, rl): (Vec<&str>, Vec<&str>) =
            (w.stdout.lines().collect(), r.stdout.lines().collect());
        let mut detail = format!(
            "stdout: wine {} líneas / rust {} líneas",
            wl.len(),
            rl.len()
        );
        for i in 0..wl.len().max(rl.len()) {
            let (a, b) = (wl.get(i).copied(), rl.get(i).copied());
            if a != b {
                detail.push_str(&format!(
                    "\n  línea {i}:\n    wine: {:?}\n    rust: {:?}",
                    a.unwrap_or("<fin>"),
                    b.unwrap_or("<fin>")
                ));
                break;
            }
        }
        fails.push(detail);
    }

    if w.code != r.code {
        fails.push(format!("exit: wine {:?} / rust {:?}", w.code, r.code));
    }

    for rel in check_files {
        let wb = read_file_norm(&wine_dir.join(rel));
        let rb = read_file_norm(&rust_dir.join(rel));
        if wb != rb {
            let diff = wb.iter().zip(rb.iter()).position(|(a, b)| a != b);
            fails.push(format!(
                "fichero {rel}: wine {} bytes / rust {} bytes{}",
                wb.len(),
                rb.len(),
                diff.map(|d| format!(", diff en byte {d}")).unwrap_or_default()
            ));
        }
    }

    if !fails.is_empty() {
        eprintln!("DIFF [{label}] {}", args.join(" "));
        for f in &fails {
            eprintln!("  {f}");
        }
    }
    fails
}

fn corpus_rel(rel: &str) -> PathBuf {
    corpus_dir().join(rel)
}

/// Files para el stage de solo lectura.
fn readonly_files() -> Vec<PathBuf> {
    [
        "substrate-data/1_6_4-survival/level.dat",
        "substrate-data/1_6_4-survival/region/r.0.0.mca",
        "substrate-data/1_6_4-survival/data/villages.dat",
        "substrate-data/gothic german castle/level.dat",
        "substrate-data/Climatic Islands [ENG]/level.dat",
    ]
    .iter()
    .map(|r| corpus_rel(r))
    .collect()
}

const L164: &str = "substrate-data/1_6_4-survival/level.dat";

// ---------------------------------------------------------------------------
// 1. Casos de solo lectura (stage compartido)
// ---------------------------------------------------------------------------

#[test]
fn cli_readonly_cases() {
    if !wine_available() {
        eprintln!("SKIP: wine no disponible");
        return;
    }
    let (wd, rd) = stage_pair(&readonly_files(), "ro");
    let region = "substrate-data/1_6_4-survival/region/r.0.0.mca";

    let cases: Vec<(&str, Vec<String>)> = vec![
        // -- help / usage ---------------------------------------------------
        ("help", vec!["--help".into()]),
        ("noargs", vec![]),
        ("onlypath", vec![format!("--path={L164}")]),
        ("onlycmd", vec!["--print".into()]),
        ("help-first", vec!["--help".into(), format!("--path={L164}")]),
        ("path-noval", vec![format!("--path={L164}"), "--path".into()]),
        ("json-noval", vec![format!("--path={L164}"), "--json".into()]),
        // -- print -----------------------------------------------------------
        ("print-int", vec![format!("--path={L164}/Data/GameType"), "--print".into()]),
        ("print-types", vec![format!("--path={L164}/Data/GameType"), "--print".into(), "--types".into()]),
        ("print-str", vec![format!("--path={L164}/Data/LevelName"), "--print".into()]),
        ("print-list", vec![format!("--path={L164}/Data/Player/Motion"), "--print".into()]),
        ("print-eq", vec![format!("--path={L164}/Data/GameType"), "--print=".into()]),
        ("spaceform", vec!["--path".into(), L164.to_string(), "--print".into()]),
        ("singledash", vec![format!("-path={L164}/Data/GameType"), "--print".into()]),
        ("slash", vec![format!("/path={L164}/Data/GameType"), "--print".into()]),
        ("dashdash", vec![format!("--path={L164}"), "--".into(), "--print".into()]),
        ("path-twice", vec![
            format!("--path={L164}/Data/GameType"),
            format!("--path={L164}/Data/SpawnX"),
            "--print".into(),
        ]),
        ("types-first", vec!["--types".into(), "--print".into(), format!("--path={L164}/Data/GameType")]),
        ("bool-plus", vec![format!("--path={L164}/Data/GameType"), "--print+".into()]),
        ("bool-minus", vec![format!("--path={L164}/Data/GameType"), "--print-".into()]),
        ("types-minus", vec![format!("--path={L164}/Data/GameType"), "--print".into(), "--types-".into()]),
        ("unknown-opt", vec![format!("--path={L164}/Data/GameType"), "--foo".into(), "--print".into()]),
        ("unknown-opt-val", vec![format!("--path={L164}/Data/GameType"), "--foo=bar".into(), "--print".into()]),
        ("last-wins-print", vec![format!("--path={L164}/Data/GameType"), "--print".into(), "--printtree".into()]),
        ("last-wins-tree", vec![format!("--path={L164}/Data/GameType"), "--printtree".into(), "--print".into()]),
        // -- printtree ---------------------------------------------------------
        ("tree", vec![format!("--path={L164}"), "--printtree".into()]),
        ("tree-types", vec![format!("--path={L164}"), "--printtree".into(), "--types".into()]),
        ("tree-sub", vec![format!("--path={L164}/Data/Player"), "--printtree".into()]),
        ("tree-region", vec![format!("--path={region}"), "--printtree".into()]),
        ("tree-chunk", vec![format!("--path={region}/0.3"), "--printtree".into()]),
        ("tree-empty-list", vec![
            "--path=substrate-data/1_6_4-survival/data/villages.dat/data/Villages".into(),
            "--printtree".into(),
        ]),
        ("tree-space", vec![
            "--path=substrate-data/gothic german castle/level.dat".into(),
            "--printtree".into(),
        ]),
        ("tree-brackets", vec![
            "--path=substrate-data/Climatic Islands [ENG]/level.dat".into(),
            "--printtree".into(),
        ]),
        // -- print sobre no-tags (Directory / RegionFile) -----------------------
        ("print-dir", vec![
            "--path=substrate-data/1_6_4-survival".into(),
            "--print".into(),
        ]),
        ("print-regionfile", vec![format!("--path={region}"), "--print".into()]),
    ];

    let mut all_fails = Vec::new();
    let mut checked = 0;
    for (label, args) in &cases {
        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let fails = compare_case(label, &wd, &rd, &args_ref, &[]);
        if !fails.is_empty() {
            all_fails.push(format!("[{label}] {}", args_ref.join(" ")));
            for f in &fails {
                all_fails.push(format!("  {f}"));
            }
        }
        checked += 1;
    }

    assert!(all_fails.is_empty(), "{} caso(s) con diff:\n{}", all_fails.len() / 2, all_fails.join("\n"));
    eprintln!("readonly: {checked} casos OK");
}

// ---------------------------------------------------------------------------
// 2. Casos de mutación (setvalue / setlist / json)
// ---------------------------------------------------------------------------

#[test]
fn cli_mutation_cases() {
    if !wine_available() {
        eprintln!("SKIP: wine no disponible");
        return;
    }
    let region = "substrate-data/1_6_4-survival/region/r.0.0.mca";
    let longarr = "substrate-data/gothic german castle/data/mfix_strongholds.dat";

    // (label, files del stage, args, ficheros a comparar por bytes)
    type MutCase<'a> = (&'a str, Vec<PathBuf>, Vec<String>, Vec<String>);
    let cases: Vec<MutCase<'_>> = vec![
        // -- setvalue ----------------------------------------------------------
        (
            "setvalue-int",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/GameType"), "--setvalue=7".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-str",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/LevelName"), "--setvalue=hola-mundo".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-str-spaces",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/LevelName"), "--setvalue= a ".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-float-spaces",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/Player/abilities/flySpeed"), "--setvalue= 0.75 ".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-double-elem",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/Player/Motion/1"), "--setvalue=9.5".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-overflow-byte",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/initialized"), "--setvalue=300".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-bad",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/GameType"), "--setvalue=abc".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-empty",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/GameType"), "--setvalue=".into()],
            vec![],
        ),
        (
            "setvalue-compound",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data"), "--setvalue=7".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-list",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/Player/Motion"), "--setvalue=7".into()],
            vec![L164.to_string()],
        ),
        (
            "setvalue-file-nre",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}"), "--setvalue=7".into()],
            vec![],
        ),
        (
            "setvalue-extras",
            vec![corpus_rel(L164)],
            vec![
                format!("--path={L164}/Data/GameType"),
                "--setvalue=5".into(),
                "6".into(),
                "7".into(),
            ],
            vec![L164.to_string()],
        ),
        (
            "setvalue-last-wins-setlist",
            vec![corpus_rel(L164)],
            vec![
                format!("--path={L164}/Data/Player/Motion"),
                "--setvalue=1.5".into(),
                "--setlist=2.5".into(),
            ],
            vec![L164.to_string()],
        ),
        (
            "setvalue-longarray",
            vec![corpus_rel(longarr)],
            vec![format!("--path={longarr}/data/Positions"), "--setvalue=7".into()],
            vec![longarr.to_string()],
        ),
        // -- setlist -----------------------------------------------------------
        (
            "setlist-motion",
            vec![corpus_rel(L164)],
            vec![
                format!("--path={L164}/Data/Player/Motion"),
                "--setlist=1.5 2.5 3.5 4.5".into(),
            ],
            vec![L164.to_string()],
        ),
        (
            "setlist-clear",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/Player/Motion"), "--setlist=".into()],
            vec![L164.to_string()],
        ),
        (
            "setlist-ender-empty-end",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/Player/EnderItems"), "--setlist=1".into()],
            vec![L164.to_string()],
        ),
        (
            "setlist-compounds",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/Player/Attributes"), "--setlist=1".into()],
            vec![L164.to_string()],
        ),
        (
            "setlist-compound-nre",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/GameRules"), "--setlist=1 2 3".into()],
            vec![],
        ),
        (
            "setlist-file-nre",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}"), "--setlist=1".into()],
            vec![],
        ),
        // -- json ----------------------------------------------------------------
        (
            "json-file",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}"), "--json=out.json".into()],
            vec!["out.json".to_string()],
        ),
        (
            "json-tag",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/GameType"), "--json=out.json".into()],
            vec!["out.json".to_string()],
        ),
        (
            "json-tag-str",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}/Data/LevelName"), "--json=out.json".into()],
            vec!["out.json".to_string()],
        ),
        (
            "json-regionfile",
            vec![corpus_rel(region)],
            vec![format!("--path={region}"), "--json=out.json".into()],
            vec!["out.json".to_string()],
        ),
        (
            "json-dir",
            vec![corpus_rel(L164)],
            vec![
                "--path=substrate-data/1_6_4-survival".into(),
                "--json=out.json".into(),
            ],
            vec!["out.json".to_string()],
        ),
        (
            "json-noval-nre",
            vec![corpus_rel(L164)],
            vec![format!("--path={L164}"), "--json".into()],
            vec![],
        ),
    ];

    let mut all_fails = Vec::new();
    let mut checked = 0;
    for (i, (label, files, args, check)) in cases.iter().enumerate() {
        // Stage propio por caso: el wine side muta el fichero.
        let name = format!("mut{i:02}");
        let (wd, rd) = stage_pair(files, &name);

        // json-notruncate: pre-crear out.json con 500 'X' (File.OpenWrite no
        // trunca → el resto del fichero viejo sobrevive).
        if *label == "json-tag" {
            for side in [&wd, &rd] {
                std::fs::write(side.join("out.json"), vec![b'X'; 500]).unwrap();
            }
        }

        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let check_ref: Vec<&str> = check.iter().map(|s| s.as_str()).collect();
        let fails = compare_case(label, &wd, &rd, &args_ref, &check_ref);
        if !fails.is_empty() {
            all_fails.push(format!("[{label}] {}", args_ref.join(" ")));
            for f in &fails {
                all_fails.push(format!("  {f}"));
            }
        }
        checked += 1;
    }

    assert!(
        all_fails.is_empty(),
        "{} caso(s) con diff:\n{}",
        all_fails.len() / 2,
        all_fails.join("\n")
    );
    eprintln!("mutación: {checked} casos OK");
}

// ---------------------------------------------------------------------------
// 3. Sweep del corpus (printtree + json, todos los .dat/.nbt)
// ---------------------------------------------------------------------------

#[test]
fn cli_corpus_sweep() {
    if !wine_available() {
        eprintln!("SKIP: wine no disponible");
        return;
    }
    let files: Vec<PathBuf> = {
        let mut out = Vec::new();
        let mut stack = vec![corpus_dir()];
        while let Some(dir) = stack.pop() {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                    } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        if ext == "dat" || ext == "nbt" {
                            out.push(path);
                        }
                    }
                }
            }
        }
        out.sort();
        out
    };
    assert!(!files.is_empty(), "ningún .dat/.nbt en el corpus");
    let (wd, rd) = stage_pair(&files, "sweep");

    let mut checked = 0;
    let mut fails = Vec::new();
    for path in &files {
        let rel = path.strip_prefix(corpus_dir()).unwrap().to_string_lossy().to_string();

        // printtree (read-only: sin modifies → Root.Save no escribe).
        let args = [format!("--path={rel}"), "--printtree".to_string()];
        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let f = compare_case(&format!("tree {rel}"), &wd, &rd, &args_ref, &[]);
        if !f.is_empty() {
            fails.push(format!("tree {rel}"));
        }

        // json (escribe out.json en cada side; se sobrescribe por fichero).
        let out_json = "out.json";
        let args = [
            format!("--path={rel}"),
            format!("--json={out_json}"),
        ];
        let args_ref: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let f = compare_case(
            &format!("json {rel}"),
            &wd,
            &rd,
            &args_ref,
            &[out_json],
        );
        if !f.is_empty() {
            fails.push(format!("json {rel}"));
        }
        checked += 1;
    }

    assert!(fails.is_empty(), "{} fichero(s) con diff:\n{}", fails.len(), fails.join("\n"));
    eprintln!("sweep: {checked} ficheros OK (printtree + json)");
}