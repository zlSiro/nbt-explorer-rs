//! Tests de integración contra el **oráculo Wine**: `NBTExplorer-2.8.0/NBTUtil.exe`
//! (2.8.0, wine 11.23) sobre el corpus `analysis/corpus/`.
//!
//! Cuatro comparaciones:
//! 1. **printtree** — `NBTUtil --printtree` vs [`nbt_core::text::print_tree`].
//! 2. **json** — `NBTUtil --json` vs [`nbt_core::tags::json::serialize`].
//! 3. **round-trip** — read (GZip→None) → write → bytes idénticos (descomprimido).
//! 4. **region round-trip** — ídem para el primer chunk de cada `.mca`/`.mcr`.
//!
//! Particularidades del oráculo (verificadas con probes):
//! - **Path relativo obligatorio**: `Path.GetPathRoot` de wine devuelve `\`
//!   para un path absoluto → `DirectoryDataNode("\\")` no enumera → 0 nodos.
//!   Con path relativo, `NbtPathEnumerator` cae al fallback
//!   `Directory.GetCurrentDirectory()` (= CWD de wine).
//! - **`Root.Save()` tras cada Process** (`ConsoleRunner.Run`): hasta
//!   `--printtree` reescribe el fichero → los tests de wine corren sobre
//!   **copias staging** en `/tmp/opencode/` (corpus inmutable, regla Fase 0).
//! - Cada test de wine tiene su propio stage dir (cargo test paraleliza).

use std::path::{Path, PathBuf};
use std::process::Command;

use nbt_core::tags::io::NbtTree;
use nbt_core::text;
use nbt_core::tree::node::NodeTree;

/// Raíz del repo (desde `crates/nbt-core/tests/oracle.rs`).
fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap().parent().unwrap().to_path_buf()
}

fn corpus_dir() -> PathBuf {
    repo_root().join("analysis/corpus")
}

fn nbtutil() -> PathBuf {
    repo_root().join("NBTExplorer-2.8.0/NBTUtil.exe")
}

fn wine_available() -> bool {
    Command::new("wine")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Ejecuta NBTUtil vía wine con CWD = `dir` y devuelve stdout (normalizado).
///
/// `LANG`/`LC_ALL=C`: NBTUtil formatea floats con `CultureInfo.CurrentCulture`
/// (wine lo deriva del locale) — con es-AR saca `0,08` en vez de `0.08`.
/// C → cultura invariante → punto. (Nota de paridad: la GUI 2.8.0 en Windows
/// es-AR también comas; el port usa invariant.)
fn nbtutil_run(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("wine")
        .arg(nbtutil())
        .args(args)
        .current_dir(dir)
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .output()
        .expect("wine no disponible");
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    stdout.replace("\r\n", "\n")
}

/// Lista recursiva de ficheros `.dat`/`.nbt`/`.mcr`/`.mca` del corpus.
fn corpus_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![corpus_dir()];
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if matches!(ext, "dat" | "nbt" | "mcr" | "mca") {
                        out.push(path);
                    }
                }
            }
        }
    }
    out.sort();
    out
}

fn is_dat_or_nbt(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.ends_with(".dat") || name.ends_with(".nbt")
}

/// Copia `files` (del corpus) a `/tmp/opencode/nbt-oracle-<name>/<rel>`
/// preservando la estructura. `Root.Save()` reescribe el input → corpus
/// inmutable exige staging. Devuelve el stage dir (= CWD de wine).
fn stage_corpus(files: &[PathBuf], name: &str) -> PathBuf {
    let stage = PathBuf::from("/tmp/opencode").join(format!("nbt-oracle-{name}"));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).unwrap();
    for path in files {
        let rel = path.strip_prefix(corpus_dir()).unwrap();
        let dst = stage.join(rel);
        std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
        std::fs::copy(path, dst).unwrap();
    }
    stage
}

/// `NbtFileDataNode.TryCreateFrom`: **GZip → None** (sin Zlib — un
/// `level.dat_old` zlib no abre en 2.8.0; paridad documentada).
fn read_nbt_file(path: &Path) -> Option<NbtTree> {
    use nbt_core::sources::nbt_file::CompressionType;
    for c in [CompressionType::GZip, CompressionType::None] {
        if let Ok(t) = nbt_core::sources::nbt_file::NbtFile::new(path).read_with(c) {
            return Some(t);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 1. printtree vs oráculo
// ---------------------------------------------------------------------------

/// Líneas del árbol de la salida de NBTUtil (empiezan con espacio y
/// contienen ` + `; las de estado `/path: OK` y `Operation complete...`
/// no tienen sangría inicial).
fn oracle_printtree_lines(stage: &Path, rel: &str) -> Vec<String> {
    let out = nbtutil_run(stage, &[&format!("--path={rel}"), "--printtree"]);
    out.lines()
        .filter(|l| l.starts_with(' ') && l.contains(" + "))
        .map(|l| l.to_string())
        .collect()
}

fn our_printtree_lines(path: &Path) -> Vec<String> {
    let mut tree = NodeTree::open_file(path).expect("open_file");
    let r = tree.root();
    // El enumerador del CLI expande el target (NbtPathEnumerator.
    // EnumerateNodes → containerNode.Expand() por nivel) → el root NbtFile
    // carga su árbol ANTES del print (NodeDisplay con conteo).
    tree.expand(r).expect("expand root");
    text::print_tree(&mut tree, r, false)
        .lines()
        .map(|l| l.to_string())
        .collect()
}

#[test]
fn printtree_matches_oracle() {
    if !wine_available() {
        eprintln!("SKIP: wine no disponible");
        return;
    }
    // Solo level.dat y ficheros .dat/.nbt sueltos (los .mca/.mcr tienen
    // muchos chunks → salida enorme; los cubre el round-trip).
    let files: Vec<PathBuf> = corpus_files().into_iter().filter(|p| is_dat_or_nbt(p)).collect();
    assert!(!files.is_empty(), "ningún .dat/.nbt en el corpus");
    let stage = stage_corpus(&files, "printtree");

    let mut checked = 0;
    let mut mismatches = Vec::new();
    for path in &files {
        let rel = path.strip_prefix(corpus_dir()).unwrap().to_string_lossy().to_string();
        let oracle = oracle_printtree_lines(&stage, &rel);
        let ours = our_printtree_lines(path);
        checked += 1;
        if oracle != ours {
            mismatches.push((rel, oracle, ours));
        }
    }

    if !mismatches.is_empty() {
        let mut msg = format!("{} mismatch(s) de printtree:\n", mismatches.len());
        for (rel, oracle, ours) in &mismatches {
            msg.push_str(&format!("\n=== {rel}\n--- oracle ({} líneas) vs ours ({} líneas)\n", oracle.len(), ours.len()));
            for (i, (o, m)) in oracle.iter().zip(ours.iter()).enumerate() {
                if o != m {
                    msg.push_str(&format!("  línea {i}:\n    oracle: {o:?}\n    ours:   {m:?}\n"));
                }
            }
            if oracle.len() != ours.len() {
                let longer = if oracle.len() > ours.len() { (&oracle[..], "oracle") } else { (&ours[..], "ours") };
                let extra = &longer.0[ours.len().min(oracle.len())..];
                msg.push_str(&format!("  extra en {}:\n", longer.1));
                for l in extra.iter().take(5) {
                    msg.push_str(&format!("    {l:?}\n"));
                }
            }
        }
        panic!("{msg}");
    }
    eprintln!("printtree: {checked} ficheros OK");
}

// ---------------------------------------------------------------------------
// 2. json vs oráculo
// ---------------------------------------------------------------------------

#[test]
fn json_matches_oracle() {
    if !wine_available() {
        eprintln!("SKIP: wine no disponible");
        return;
    }
    let files: Vec<PathBuf> = corpus_files().into_iter().filter(|p| is_dat_or_nbt(p)).collect();
    assert!(!files.is_empty());
    let stage = stage_corpus(&files, "json");

    let mut checked = 0;
    let mut skipped = 0;
    let mut mismatches = Vec::new();
    for path in &files {
        let rel = path.strip_prefix(corpus_dir()).unwrap().to_string_lossy().to_string();
        let json_out = stage.join("oracle-json.tmp");
        let _ = std::fs::remove_file(&json_out);
        nbtutil_run(&stage, &[
            &format!("--path={rel}"),
            "--json=oracle-json.tmp",
        ]);
        let oracle_json = std::fs::read_to_string(&json_out).unwrap_or_default();

        // Nuestro JSON: `JsonOperation.Process` — NodeTree (open_file, GZip→
        // None como TryCreateFrom) → root node → `json_operation` (expand +
        // Nodes en orden TagKey → root.Add(NodeName, Tag) → serialize). Un
        // .dat_old zlib no abre en ninguno de los dos lados → skip.
        if read_nbt_file(path).is_none() {
            skipped += 1;
            continue;
        }
        let mut tree = NodeTree::open_file(path).expect("open_file");
        let r = tree.root();
        let ours = tree.json_operation(r);

        checked += 1;
        if oracle_json.trim() != ours.trim() {
            mismatches.push((rel, oracle_json, ours));
        }
    }

    if !mismatches.is_empty() {
        let mut msg = format!("{} mismatch(s) de JSON:\n", mismatches.len());
        for (rel, o, m) in &mismatches {
            msg.push_str(&format!("\n=== {rel}\n  oracle: {} bytes\n  ours:   {} bytes\n", o.len(), m.len()));
            // Primera diferencia (contexto ±40 bytes).
            let ob = o.as_bytes();
            let mb = m.as_bytes();
            let diff = ob.iter().zip(mb.iter()).position(|(a, b)| a != b).unwrap_or(ob.len().min(mb.len()));
            let start = diff.saturating_sub(40);
            msg.push_str(&format!(
                "  diff en byte {diff}:\n    oracle: {:?}\n    ours:   {:?}\n",
                std::str::from_utf8(&ob[start..(start + 80).min(ob.len())]).unwrap_or("?"),
                std::str::from_utf8(&mb[start..(start + 80).min(mb.len())]).unwrap_or("?"),
            ));
        }
        panic!("{msg}");
    }
    eprintln!("json: {checked} ficheros OK ({skipped} sin compresión reconocida)");
}

// ---------------------------------------------------------------------------
// 3. round-trip (read → save → bytes idénticos descomprimidos)
// ---------------------------------------------------------------------------

/// Compara los bytes NBT descomprimidos de dos escrituras (read → write_to).
/// `None` = ni GZip ni None lo leen (p.ej. `.dat_old` zlib → skip, paridad
/// con `TryCreateFrom` que tampoco los abre).
fn roundtrip_same(path: &Path) -> Option<bool> {
    let tree = read_nbt_file(path)?;
    let mut buf = Vec::new();
    tree.write_to(&mut buf).expect("write_to");

    // Releer y comparar.
    let tree2 = NbtTree::read_from(&mut std::io::Cursor::new(&buf)).expect("re-read");
    let mut buf2 = Vec::new();
    tree2.write_to(&mut buf2).expect("write_to 2");
    Some(buf == buf2)
}

#[test]
fn roundtrip_all_corpus_files() {
    let files = corpus_files();
    assert!(!files.is_empty());
    let mut checked = 0;
    let mut skipped = 0;
    let mut failures = Vec::new();

    for path in &files {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        // level.dat / .dat / .nbt / .mcr / .dat_old / .dat_mcr (NBTFile).
        if !(name.ends_with(".dat")
            || name.ends_with(".nbt")
            || name.ends_with(".dat_old")
            || name.ends_with(".dat_mcr"))
        {
            continue;
        }
        match roundtrip_same(path) {
            Some(true) => checked += 1,
            Some(false) => failures.push(path.display().to_string()),
            None => skipped += 1,
        }
    }

    assert!(checked > 0);
    if !failures.is_empty() {
        panic!("round-trip falló en {} fichero(s):\n{}", failures.len(), failures.join("\n"));
    }
    eprintln!("round-trip: {checked} ficheros OK ({skipped} skip)");
}

// ---------------------------------------------------------------------------
// 4. region round-trip (read chunk → write → comparar)
// ---------------------------------------------------------------------------

#[test]
fn region_roundtrip() {
    let files = corpus_files();
    let mut checked = 0;
    let mut failures = Vec::new();

    for path in &files {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !(name.ends_with(".mca") || name.ends_with(".mcr")) {
            continue;
        }
        let mut rf = match nbt_core::sources::region_file::RegionFile::new(path) {
            Ok(rf) => rf,
            Err(_) => continue,
        };
        // Contar chunks y round-trip el primero.
        let mut found = 0;
        for x in 0..32 {
            for z in 0..32 {
                if rf.has_chunk(x, z) {
                    found += 1;
                    if found == 1 {
                        let tree = rf.get_chunk(x, z).expect("get_chunk");
                        if let Some(tree) = tree {
                            let mut buf = Vec::new();
                            tree.write_to(&mut buf).expect("write");
                            let tree2 = NbtTree::read_from(&mut std::io::Cursor::new(&buf)).expect("reread");
                            let mut buf2 = Vec::new();
                            tree2.write_to(&mut buf2).expect("write2");
                            if buf != buf2 {
                                failures.push(format!("{} chunk {x},{z}", path.display()));
                            }
                        }
                    }
                }
            }
        }
        if found > 0 {
            checked += 1;
        }
    }

    if !failures.is_empty() {
        panic!("region round-trip falló:\n{}", failures.join("\n"));
    }
    eprintln!("region round-trip: {checked} regiones OK");
}