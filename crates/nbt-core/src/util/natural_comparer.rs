//! Port de `NBTExplorer.Utility.NaturalComparer` (implementation by Justin Jones,
//! CPOL) — comparación "natural": `chunk2` < `chunk10` (números como número).
//!
//! Algoritmo fiel:
//! 1. Quitar **todos** los espacios (`.Replace(" ", "")`).
//! 2. Trocear en partes alfanuméricas y numéricas (`Regex.Split(x, "(-?[0-9]+)")`
//!    captura los números como partes propias; los separadores vacíos aparecen
//!    como `""` — en .NET `Regex.Split` **incluye** las capturas y los textos
//!    entre capturas, sin separador vacío al inicio/final).
//! 3. Comparar parte a parte: si difieren → `PartCompare` (ambas numéricas →
//!    comparación numérica; si no → `string.CompareTo` ordinal-culture).
//! 4. Si todas las partes comunes son iguales → longitud de lista de partes.
//!
//! Nota: el original cachea el troceo por string en un `Dictionary`
//! (memoización); aquí se recalcula (suficiente para ordenar resultados de
//! búsqueda; el port GUI puede añadir memoización).

/// Comparador natural entre strings.
#[derive(Debug, Clone, Copy, Default)]
pub struct NaturalComparer;

impl NaturalComparer {
    /// `NaturalComparer.Compare(x, y)`.
    pub fn compare(&self, x: &str, y: &str) -> std::cmp::Ordering {
        if x == y {
            return std::cmp::Ordering::Equal;
        }
        let x1 = split_parts(x);
        let y1 = split_parts(y);

        for (a, b) in x1.iter().zip(y1.iter()) {
            if a != b {
                return part_compare(a, b);
            }
        }
        // C#: `y1.Length > x1.Length → 1`; `x1 > y1 → -1` (orden invertido
        // respecto a Rust: más partes = "mayor"). Fiel: si y es más largo →
        // Greater (x menor).
        if y1.len() > x1.len() {
            std::cmp::Ordering::Greater
        } else if x1.len() > y1.len() {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    }
}

/// `Regex.Split(s.Replace(" ", ""), "(-?[0-9]+)")` con captures.
///
/// .NET `Regex.Split` con un patrón que tiene un grupo capturable: el
/// resultado alterna texto y capturas. Ejemplo: `"chunk2"` → `["chunk", "2", ""]`
/// (el final vacío **sí** aparece porque el patrón matchea hasta el final);
/// `"2"` → `["", "2", ""]`.
fn split_parts(s: &str) -> Vec<String> {
    let cleaned: String = s.chars().filter(|c| *c != ' ').collect();
    let mut out: Vec<String> = Vec::new();
    let bytes = cleaned.as_bytes();
    let mut i = 0;
    let mut last = 0;

    while i < bytes.len() {
        if bytes[i] == b'-' {
            // número con signo opcional: -?[0-9]+
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 {
                // captura "-NNN"
                out.push(cleaned[last..i].to_string());
                out.push(cleaned[i..j].to_string());
                last = j;
                i = j;
                continue;
            }
        } else if bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            out.push(cleaned[last..i].to_string());
            out.push(cleaned[i..j].to_string());
            last = j;
            i = j;
            continue;
        }
        i += 1;
    }
    out.push(cleaned[last..].to_string());
    out
}

/// `PartCompare(left, right)`: ambas enteras → comparación numérica;
/// si no → `string.CompareTo` (ordinal en la práctica para estos inputs).
fn part_compare(left: &str, right: &str) -> std::cmp::Ordering {
    if let (Ok(x), Ok(y)) = (parse_i32(left), parse_i32(right)) {
        return x.cmp(&y);
    }
    // .NET String.CompareTo: comparación cultural; para las partes alfanuméricas
    // resultantes (charset [A-Za-z._-]) ordinal == cultural.
    left.cmp(right)
}

/// `int.TryParse` estricto (opcional `-`).
fn parse_i32(s: &str) -> Result<i32, ()> {
    let (neg, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    if digits.is_empty() {
        return Err(());
    }
    let mut n: i64 = 0;
    for c in digits.chars() {
        if !c.is_ascii_digit() {
            return Err(());
        }
        n = n * 10 + (c as u8 - b'0') as i64;
        if n > (1 << 31) {
            return Err(());
        }
    }
    if neg {
        if n > 1 << 31 {
            return Err(());
        }
        Ok(-(n as i32))
    } else {
        if n > i32::MAX as i64 {
            return Err(());
        }
        Ok(n as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn natural_ordering() {
        let c = NaturalComparer;
        assert_eq!(c.compare("chunk2", "chunk10"), Ordering::Less);
        assert_eq!(c.compare("chunk10", "chunk2"), Ordering::Greater);
        assert_eq!(c.compare("a2", "a2"), Ordering::Equal);
        assert_eq!(c.compare("a2b", "a2b"), Ordering::Equal);
        assert_eq!(c.compare("a2b", "a2c"), Ordering::Less);
        assert_eq!(c.compare("a10", "a9"), Ordering::Greater);
        // espacios ignorados
        assert_eq!(c.compare("a 2", "a2"), Ordering::Equal);
        // negativo
        assert_eq!(c.compare("-1", "-2"), Ordering::Greater);
        // prefijo común
        assert_eq!(c.compare("abc", "abcd"), Ordering::Less);
    }

    #[test]
    fn split_matches_dotnet() {
        // "chunk2" → ["chunk","2",""]; "2" → ["","2",""]
        assert_eq!(split_parts("chunk2"), vec!["chunk", "2", ""]);
        assert_eq!(split_parts("2"), vec!["", "2", ""]);
        assert_eq!(split_parts("abc"), vec!["abc"]);
        assert_eq!(split_parts("-5x"), vec!["", "-5", "x"]);
        assert_eq!(split_parts("a 1 b"), vec!["a", "1", "b"]);
    }
}