//! Port de **NDesk.Options** (el subset que usa NBTUtil): reconocimiento de
//! argumentos.
//!
//! `OptionSet.Parse` (Options.cs 742-765) + `Parse(string, OptionContext)`
//! (802-838) + `ParseValue` (840-857):
//!
//! - Regex `^(?<flag>--|-|/)(?<name>[^:=]+)((?<sep>[:=])(?<value>.*))?$` —
//!   flag `--`, `-` o `/`; name sin `:`/`=`; sep+value opcionales (value
//!   puede ser vacío: `--path=` → `""`).
//! - Opción **None** (`--print`): action(v[0]=name) inmediato; `--print=x`
//!   igual (el value se ignora).
//! - Opción **Required** (`--path=`): con sep → ParseValue(v) inmediato;
//!   sin sep → queda *pendiente* y el argumento **siguiente** es su valor
//!   (`--path x`); al final del parse, si queda pendiente → `Invoke` con
//!   `OptionValues` vacío → `v[0]` → `ArgumentOutOfRangeException` unhandled.
//! - `Invoke` limpia `c.Option` + `OptionValues` (Options.cs 453-459).
//! - Desconocido (con o sin regex) → `Unprocessed` → action `<>` (siempre
//!   presente en NBTUtil) → `Values.Add` según `_currentKey`.
//! - `--` → deja de procesar opciones; lo demás va a `<>`.
//! - `ParseBool` (`--print+`/`--print-`): sufijo +/- sobre opción conocida
//!   → mismo action (el value se ignora).
//! - `ParseBundledValue` (flag `-`): solo para opciones de 1 carácter —
//!   las de NBTUtil son todas multinombre → **siempre false** (i==0).
//! - `ValueSeparators`: ningún prototipo los declara → value único.

/// `Option.OptionValueType` (subset: None y Required — NBTUtil no usa
/// Optional).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionValueType {
    /// Bandera (action inmediato, el value del `=x` se ignora).
    None,
    /// Requiere valor (`=` inline o argumento siguiente).
    Required,
}

/// Argumento ya partido por el regex de `ValueOption`.
#[derive(Debug, Clone, Copy)]
pub struct OptionParts<'a> {
    /// `--`, `-` o `/`.
    pub flag: &'a str,
    /// Nombre (`[^:=]+`).
    pub name: &'a str,
    /// `:` o `=` si venía sep+value.
    #[allow(dead_code)] // parte del regex C#; el parse solo usa sep/value
    pub sep: Option<char>,
    /// Value (puede ser vacío).
    pub value: Option<&'a str>,
}

/// Port de `GetOptionParts` (regex `ValueOption`, Options.cs 780-800).
///
/// Equivalencia con el regex: flag por prefix (`--` antes que `-`), name =
/// prefijo sin `:`/`=` (1+), sep+value si el resto empieza con `:`/`=`.
/// `--=x` → con flag `--` el name quedaría vacío → regex backtrack a flag
/// `-`, name `-`: aquí `strip_prefix("--")` da rest `=x` → name vacío →
/// `None` (mismo resultado observable: `<>`).
pub fn get_option_parts(argument: &str) -> Option<OptionParts<'_>> {
    let (flag, rest) = [("--", "--"), ("-", "-"), ("/", "/")]
        .into_iter()
        .find_map(|(prefix, flag)| argument.strip_prefix(prefix).map(|r| (flag, r)))?;

    // name = [^:=]+ (1 o más)
    let name_end = rest.find([':', '=']).unwrap_or(rest.len());
    if name_end == 0 {
        return None;
    }
    let name = &rest[..name_end];

    if name_end == rest.len() {
        return Some(OptionParts {
            flag,
            name,
            sep: None,
            value: None,
        });
    }
    let sep = rest.as_bytes()[name_end] as char; // ':' o '='
    Some(OptionParts {
        flag,
        name,
        sep: Some(sep),
        value: Some(&rest[name_end + 1..]),
    })
}

/// `ParseBool` (859-874): ¿`name` acaba en `+`/`-` y la base es conocida?
/// Devuelve la base; el action recibe el argumento completo como value (y lo
/// ignora, fiel a `--print+`).
pub fn bool_suffix(name: &str) -> Option<&str> {
    let last = name.as_bytes().last()?;
    if matches!(*last, b'+' | b'-') {
        Some(&name[..name.len() - 1])
    } else {
        None
    }
}