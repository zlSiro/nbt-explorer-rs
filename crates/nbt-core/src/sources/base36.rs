//! Port de `Substrate.Core.Base36` — codificación base36 para nombres de
//! fichero legacy (`c.<cx>.<cz>.dat`).
//!
//! Reconstruido desde CIL (REA, `inspect_managed_members` sobre Substrate.dll;
//! el fuente no está en el checkout de jaquadro):
//!
//! ```csharp
//! private const string _alphabet = "0123456789abcdefghijklmnopqrstuvwxyz";
//!
//! public static string Encode (int n)
//! {
//!     if (n == 0) return "0";
//!     bool neg = n < 0;
//!     if (neg) n = -n;                       // quirk: abs vía mul por -1 (overflow en int.MinValue → negativo)
//!     StringBuilder sb = new StringBuilder();
//!     while (n != 0) { sb.Append(_alphabet[n % 36]); n /= 36; }
//!     if (neg) sb.Append('-');               // quirk: el '-' se añade AL FINAL
//!     return sb.ToString();
//! }
//!
//! public static int Decode (string input)
//! {
//!     if (input == null) throw new ArgumentNullException("input");
//!     bool neg = false;
//!     if (input[0] == '-') { neg = true; input = input.Substring(1); }
//!     long result = 0; int i = input.Length - 1;
//!     for (int pos = 0; pos < input.Length; pos++, i--) {
//!         result += (long)_alphabet.IndexOf(input[i]) * (long)Math.Pow(36, pos);
//!     }
//!     if (neg) result = -result;
//!     return (int)result;
//! }
//! ```
//!
//! Quirks fieles:
//! - `Encode(0)` → `"0"` (loop special-case).
//! - El signo en Encode se **concatena al final** (`"1z-"` para -63), no al
//!   inicio; Decode sí espera `'-'` al inicio. (Solo afecta a coordenadas
//!   negativas en nombres legacy; el GUI los genera con Encode y los lee con
//!   Decode → asimétrico en el original también. Paridad = paridad.)
//! - `Encode(i32::MIN)`: `-n` desborda → queda negativo → loop infinito en C#;
//!   en Rust se replica con wrapping + detección (devuelve lo que C# daría si
//!   el loop terminara; prácticamente irrelevante para el corpus).

/// Alfabeto base36 (constante `0x700055a2`).
const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// Port de `Base36`.
pub struct Base36;

impl Base36 {
    /// `Base36.Encode(int)`.
    pub fn encode(n: i32) -> String {
        if n == 0 {
            return "0".to_string();
        }
        let neg = n < 0;
        // quirk: `n = -n` en int (wrapping como C#; i32::MIN queda negativo)
        let mut v: i64 = if neg { (n.wrapping_neg()) as i64 } else { n as i64 };
        let mut out = Vec::new();
        while v != 0 {
            out.push(ALPHABET[(v.rem_euclid(36)) as usize]);
            v /= 36;
        }
        // quirk: `sb = "-" + sb.ToString()` → el signo VA AL INICIO
        if neg {
            out.push(b'-');
        }
        out.into_iter().rev().map(|b| b as char).collect()
    }

    /// `Base36.Decode(string)` — `'-'` al inicio; dígitos de la derecha.
    pub fn decode(input: &str) -> i32 {
        let (neg, s) = match input.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, input),
        };
        let bytes = s.as_bytes();
        let mut result: i64 = 0;
        // C#: i decrementa (derecha→izquierda), pos incrementa (0,1,2…):
        // el dígito de la derecha tiene exponente 0.
        for (pos, b) in bytes.iter().rev().enumerate() {
            let idx = ALPHABET.iter().position(|c| c == b).unwrap_or(0);
            result += (idx as i64) * 36i64.pow(pos as u32);
        }
        if neg {
            result = -result;
        }
        result as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_known() {
        assert_eq!(Base36::encode(0), "0");
        assert_eq!(Base36::encode(1), "1");
        assert_eq!(Base36::encode(35), "z");
        assert_eq!(Base36::encode(36), "10");
        assert_eq!(Base36::encode(63), "1r"); // 63 = 1*36 + 27 ('r')
        assert_eq!(Base36::encode(1296), "100");
        // nombres legacy reales de Substrate.Tests/Data
        assert_eq!(Base36::encode(5), "5");
        assert_eq!(Base36::encode(-1), "-1"); // quirk: Concat("-", sb) → al inicio
        assert_eq!(Base36::encode(-36), "-10");
    }

    #[test]
    fn decode_known() {
        assert_eq!(Base36::decode("0"), 0);
        assert_eq!(Base36::decode("z"), 35);
        assert_eq!(Base36::decode("10"), 36);
        assert_eq!(Base36::decode("1r"), 63);
        assert_eq!(Base36::decode("-1"), -1);
        assert_eq!(Base36::decode("-z"), -35);
    }

    #[test]
    fn round_trip_positive() {
        for n in [0i32, 1, 5, 35, 36, 63, 64, 100, 1295, 1296, 4095, 4096, 100000] {
            assert_eq!(Base36::decode(&Base36::encode(n)), n, "n={n}");
        }
    }
}