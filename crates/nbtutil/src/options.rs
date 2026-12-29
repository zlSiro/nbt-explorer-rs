//! Port de `NBTUtil.ConsoleOptions` + `ConsoleCommand` + el `OptionSet`
//! NDesk construido en su constructor.
//!
//! Opciones (orden del OptionSet, ConsoleOptions.cs 37-67):
//!
//! | Prototipo | Kind | Action |
//! |---|---|---|
//! | `path=` | Required | `Path = v` |
//! | `print` | None | `Command = Print` |
//! | `printtree` | None | `Command = PrintTree` |
//! | `types` | None | `ShowTypes = true` |
//! | `json=` | Required | `Command = Json; Values.Add(v)` |
//! | `setvalue=` | Required | `Command = SetValue; _currentKey = "setvalue"; Values.Add(v) si no vacío` |
//! | `setlist=` | Required | `Command = SetList; _currentKey = "setlist"; Values.Add(v) si no vacío` |
//! | `help` | None | `Command = Help` |
//! | `<>` | ActionOption | extra: `Values.Add(v)` si `_currentKey` es setvalue/setlist |
//!
//! `Command` lo asigna la acción → **last-wins** entre banderas.
//! `_currentKey` **nunca se resetea** (fiel: sobrevive entre opciones).

use crate::help::OPTION_DESCRIPTIONS;
use crate::ndesk::{self, OptionValueType};

/// `NBTUtil.ConsoleCommand` (orden del enum — Help = 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleCommand {
    #[default]
    None,
    Print,
    PrintTree,
    SetValue,
    SetList,
    Json,
    Help,
}

/// Definición estática de opción (nombre → kind).
#[derive(Debug)]
struct OptDef {
    name: &'static str,
    kind: OptionValueType,
}

/// El OptionSet de NBTUtil (sin `<>`, que se trata aparte).
const OPTIONS: [OptDef; 8] = [
    OptDef { name: "path", kind: OptionValueType::Required },
    OptDef { name: "print", kind: OptionValueType::None },
    OptDef { name: "printtree", kind: OptionValueType::None },
    OptDef { name: "types", kind: OptionValueType::None },
    OptDef { name: "json", kind: OptionValueType::Required },
    OptDef { name: "setvalue", kind: OptionValueType::Required },
    OptDef { name: "setlist", kind: OptionValueType::Required },
    OptDef { name: "help", kind: OptionValueType::None },
];

fn lookup(name: &str) -> Option<&'static OptDef> {
    OPTIONS.iter().find(|o| o.name == name)
}

/// Port de `NBTUtil.ConsoleOptions`.
#[derive(Debug, Default)]
pub struct ConsoleOptions {
    /// `Path` (`--path=`); `None` = sin especificar.
    pub path: Option<String>,
    /// `Command` (last-wins).
    pub command: ConsoleCommand,
    /// `Values` (json=, setvalue=, setlist= + extras vía `<>`).
    pub values: Vec<String>,
    /// `ShowTypes` (`--types`).
    pub show_types: bool,

    // -- estado NDesk (OptionContext) --
    /// `_currentKey`: lo fijan las acciones de setvalue/setlist; nunca se
    /// resetea. Gatea el action `<>`.
    current_key: Option<&'static str>,
    /// `c.Option` pendiente (Required sin valor inline): el siguiente
    /// argumento es su valor.
    pending: Option<&'static OptDef>,
}

impl ConsoleOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// `ConsoleOptions.Parse(string[] args)` — port fiel de
    /// `OptionSet.Parse` + `Parse(argument, c)` + `ParseValue` + `Invoke`.
    pub fn parse(&mut self, args: &[String]) {
        // `bool process = true` — `--` lo apaga.
        let mut process = true;

        for argument in args {
            if argument == "--" {
                process = false;
                continue;
            }
            if !process {
                self.unprocessed(argument);
                continue;
            }
            if !self.parse_argument(argument) {
                self.unprocessed(argument);
            }
        }

        // `if (c.Option != null) c.Option.Invoke(c)` — Required pendiente al
        // final: Invoke con OptionValues vacío → action(v[0]) →
        // ArgumentOutOfRangeException unhandled (wine: exit 1, 0 líneas
        // stdout; probe `--json` solo).
        if let Some(def) = self.pending.take() {
            self.invoke_required(def, None);
        }
    }

    /// `Parse(string argument, OptionContext c)` (Options.cs 802-838).
    /// `false` → el argumento va a `Unprocessed` (`<>`).
    fn parse_argument(&mut self, argument: &str) -> bool {
        // `if (c.Option != null) { ParseValue(argument, c); return true; }`
        if let Some(def) = self.pending.take() {
            self.invoke_required(def, Some(argument));
            return true;
        }

        let parts = match ndesk::get_option_parts(argument) {
            Some(p) => p,
            None => return false,
        };

        if let Some(def) = lookup(parts.name) {
            // `c.OptionName = f + n; c.Option = p;`
            match def.kind {
                OptionValueType::None => {
                    // `c.OptionValues.Add(n); c.Option.Invoke(c);`
                    self.invoke_none(def, parts.name);
                }
                OptionValueType::Required => match parts.value {
                    // ParseValue(v): Add + Count==1==Max → Invoke
                    Some(v) => self.invoke_required(def, Some(v)),
                    // ParseValue(null): nada que add, Count=0 ≠ 1 → queda
                    // pendiente (el siguiente argumento será el valor).
                    None => self.pending = Some(def),
                },
            }
            return true;
        }

        // `ParseBool`: sufijo +/- sobre opción conocida.
        if let Some(base) = ndesk::bool_suffix(parts.name) {
            if let Some(def) = lookup(base) {
                // `v = '+' ? option : null` → action(v[0]) — el value se
                // ignora en todas las opciones None de NBTUtil.
                self.invoke_none(def, parts.name);
                return true;
            }
        }

        // `ParseBundledValue(f, n, c)`: solo flag `-`; las opciones de
        // NBTUtil son todas multinombre → `Contains(name[0])` false con
        // i==0 → return false. (Fiel: nunca aplica.)
        let _ = parts.flag;
        false
    }

    /// `ParseValue` + `Invoke` para Required con valor `v` (o `None` =
    /// Invoke con values vacíos → crash fiel).
    fn invoke_required(&mut self, def: &OptDef, value: Option<&str>) {
        // action(v[0]): `OptionValues[0]` con lista vacía →
        // ArgumentOutOfRangeException unhandled (fin de args con Required
        // sin valor).
        let v = match value {
            Some(v) => v,
            None => {
                panic!(
                    "NDesk OptionValues[0] out of range: opción `{}` al final \
                     sin valor (C#: ArgumentOutOfRangeException unhandled, wine exit 1)",
                    def.name
                );
            }
        };
        // Invoke limpia c.Option (ya tomada) + OptionValues.
        match def.name {
            "path" => self.path = Some(v.to_string()),
            "json" => {
                self.command = ConsoleCommand::Json;
                self.values.push(v.to_string());
            }
            "setvalue" => {
                self.command = ConsoleCommand::SetValue;
                self.current_key = Some("setvalue");
                if !v.is_empty() {
                    self.values.push(v.to_string());
                }
            }
            "setlist" => {
                self.command = ConsoleCommand::SetList;
                self.current_key = Some("setlist");
                if !v.is_empty() {
                    self.values.push(v.to_string());
                }
            }
            _ => unreachable!(),
        }
    }

    /// Action de opción None (`v[0]` = name; todas ignoran el value).
    fn invoke_none(&mut self, def: &OptDef, _value: &str) {
        match def.name {
            "print" => self.command = ConsoleCommand::Print,
            "printtree" => self.command = ConsoleCommand::PrintTree,
            "types" => self.show_types = true,
            "help" => self.command = ConsoleCommand::Help,
            _ => unreachable!(),
        }
    }

    /// `Unprocessed` con `def = <>` (siempre presente): el argumento va al
    /// action `<>` → `switch (_currentKey)`.
    fn unprocessed(&mut self, argument: &str) {
        match self.current_key {
            Some("setvalue") | Some("setlist") => self.values.push(argument.to_string()),
            _ => {}
        }
    }

    /// `ConsoleOptions.PrintUsage` = `"Program Options:"` + descripciones.
    pub fn print_usage(&self) {
        println!("Program Options:");
        print!("{OPTION_DESCRIPTIONS}");
    }
}