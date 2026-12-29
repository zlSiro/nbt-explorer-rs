//! Bloque de descripción de opciones — bytes EXACTOS de
//! `NBTUtil.exe --help` vía wine (CRLF→LF; `analysis/oracle/nbtutil-help.txt`,
//! líneas 3-11: solo `WriteOptionDescriptions`, sin copyright ni
//! `"Program Options:"`, que emite `ConsoleOptions.PrintUsage`).
//!
//! La opción `<>` (ActionOption) no se describe. La línea de `--setlist`
//! termina con espacio y su continuación lleva 31 espacios (fiel a NDesk).
//!
//! `concat!` (rustc 1.101: la yuxtaposición de literales adyacentes ya no
//! concatena — solo en position de macro).

/// Texto embebido de `WriteOptionDescriptions` (acaba en `\n`).
pub const OPTION_DESCRIPTIONS: &str = concat!(
    "      --path=VALUE           Path to NBT tag from current directory\n",
    "      --print                Print the value(s) of a tag\n",
    "      --printtree            Print the NBT tree rooted at a tag\n",
    "      --types                Show data types when printing tags\n",
    "      --json=VALUE           Export the NBT tree rooted at a tag as JSON\n",
    "      --setvalue=VALUE       Set a single tag value\n",
    "      --setlist=VALUE        Replace a list tag's contents with one or more \n",
    "                               values.\n",
    "      --help                 Print this help message\n");
