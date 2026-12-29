//! Comandos IPC de búsqueda (Fase 3d) — port de las dos flujos de búsqueda
//! de NBTExplorer 2.8.0 + el *Chunk Finder*:
//!
//! | Comando | Origen C# |
//! |---|---|
//! | [`search_start`] / [`search_next`] | `MainForm.SearchNode` / `SearchNextNode` (`NameValueSearchState`) |
//! | [`rule_find`] | `FindReplace._buttonFind_Click` (`ContainerRuleSearchStateWin`) |
//! | [`replace_current`] | `FindReplace.ReplaceCurrent` |
//! | [`replace_all`] | `FindReplace._buttonReplaceAll_Click` + `RunContinuousReplace` |
//! | [`find_chunk`] | `FindBlock.Search` |
//! | [`expand_ancestors`] | `NodeTreeController.SelectNode`+`ExpandSelectedNode` (reveal) |
//! | [`search_cancel`] | `CancelSearchForm` cancel / `FindReplace.Reset` |
//!
//! ## Modelo de sesión
//!
//! El `SearchWorker` C# (`SearchWorker.Run`) persiste un `IEnumerator`
//! perezoso en `_searchState` y hace **un** `MoveNext` por click. En el port
//! (comandos stateless entre llamadas, árbol bloqueado por comando) se
//! **materializan todos los matches** de una vez (DFS pre-order idéntico al
//! iterador, [`nbt_core::search::find_nodes`] con
//! `terminate_on_discover=false`) y un cursor avanza uno por click
//! ([`SearchSession`]). Diferencia observable: un árbol enorme se recorre
//! entero al iniciar (vs perezoso) — mismo resultado, mismo orden.
//!
//! ## Desviaciones documentadas (3d)
//!
//! - **Sync, sin progress/cancel en-vuelo**: los comandos son síncronos y
//!   rápidos para árboles típicos, así que no hay ventana para el
//!   `CancelSearchForm` ("Searching..." + path throttled a 0.5s + Cancel).
//!   `replace_all` sobre un directorio enorme puede tardar; streaming con
//!   Tauri channels + cancel es *follow-up*.
//! - **Edición de reglas a media búsqueda**: el estado C# comparte el objeto
//!   `RuleTags` vivo (editar la regla afecta el siguiente `MoveNext`); aquí
//!   los matches se materializan al crear la sesión, así que editar la regla
//!   después no surte efecto hasta `search_cancel`/cambio de scope.
//! - **ReplaceAll no refresca nodo-a-nodo**: C# hace `SelectNode`+
//!   `ExpandSelectedNode`+`ReplaceCurrent` por descubrimiento; aquí se
//!   aplica todo y el frontend refresca una vez.

use std::sync::Mutex;

use nbt_core::search::{
    find_nodes, name_value_test, FloatRule, IntegralRule, NumericOperator, SearchRule,
    StringOperator, StringRule, WildcardOperator, WildcardRule,
};
use nbt_core::sources::region_file::anvil_coordinates;
use nbt_core::tags::node::{TagNode, TagNodeCompound, TagNodeList, TagNodeString};
use nbt_core::tags::tag_type::TagType;
use nbt_core::tree::node::{DataNodeKind, NodeCapabilities, NodeData, NodeTree};
use tauri::State;

use crate::commands::{tree, tree_mut};
use crate::state::{AppState, SearchSession};

// ---------------------------------------------------------------------------
// Reglas: wire format (JSON del frontend) → SearchRule
// ---------------------------------------------------------------------------

/// Regla de búsqueda serializable. El frontend (`FindReplaceDialog`) construye
/// el árbol de reglas (`RuleTreeController`) y lo envía con el root arriba.
///
/// - Grupos (`root`/`union`/`intersect`): usan `rules` (hijos).
/// - Hojas (`byte`..`wildcard`): usan `name` + `value` + `op`.
///
/// `op` es el string de display del dropdown (`NumericOpStrings` /
/// `StringOpStrings` / `WildcardOpStrings` shipped): `"="`, `"!="`, `">"`,
/// `"<"`, `"ANY"`, `"Contains"`, `"Does not Contain"`, `"Begins With"`,
/// `"Ends With"`.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleJson {
    /// `"root"` | `"union"` | `"intersect"` | `"byte"` | `"short"` | `"int"`
    /// | `"long"` | `"float"` | `"double"` | `"string"` | `"wildcard"`.
    pub kind: String,
    /// Hijos (solo grupos).
    #[serde(default)]
    pub rules: Vec<RuleJson>,
    /// Nombre del tag (hojas).
    #[serde(default)]
    pub name: String,
    /// Valor (hojas): texto para string/wildcard, numérico para el resto.
    #[serde(default)]
    pub value: String,
    /// Operador (hojas): string de display.
    #[serde(default)]
    pub op: String,
}

/// `ValueRuleForm.TagValueAsLong` — `long.TryParse` → si no `double.TryParse`
/// → `(long)` (trunca hacia cero) → si no `0`.
fn parse_value_long(s: &str) -> i64 {
    let t = s.trim();
    if let Ok(v) = t.parse::<i64>() {
        return v;
    }
    if let Ok(f) = t.parse::<f64>() {
        return f as i64;
    }
    0
}

/// `ValueRuleForm.TagValueAsDouble` — `double.TryParse` → si no `0`.
fn parse_value_double(s: &str) -> f64 {
    s.trim().parse::<f64>().unwrap_or(0.0)
}

fn parse_numeric_op(s: &str) -> Result<NumericOperator, String> {
    match s {
        "=" => Ok(NumericOperator::Equals),
        "!=" => Ok(NumericOperator::NotEquals),
        ">" => Ok(NumericOperator::GreaterThan),
        "<" => Ok(NumericOperator::LessThan),
        "ANY" => Ok(NumericOperator::Any),
        other => Err(format!("Unknown numeric operator: {other}")),
    }
}

fn parse_string_op(s: &str) -> Result<StringOperator, String> {
    match s {
        "=" => Ok(StringOperator::Equals),
        "!=" => Ok(StringOperator::NotEquals),
        "Contains" => Ok(StringOperator::Contains),
        "Does not Contain" => Ok(StringOperator::NotContains),
        "Begins With" => Ok(StringOperator::StartsWith),
        "Ends With" => Ok(StringOperator::EndsWith),
        "ANY" => Ok(StringOperator::Any),
        other => Err(format!("Unknown string operator: {other}")),
    }
}

fn parse_wildcard_op(s: &str) -> Result<WildcardOperator, String> {
    match s {
        "=" => Ok(WildcardOperator::Equals),
        "!=" => Ok(WildcardOperator::NotEquals),
        "ANY" => Ok(WildcardOperator::Any),
        other => Err(format!("Unknown wildcard operator: {other}")),
    }
}

impl RuleJson {
    /// Convierte a [`SearchRule`] recursivamente.
    pub fn to_search_rule(&self) -> Result<SearchRule, String> {
        let children = || -> Result<Vec<SearchRule>, String> {
            self.rules
                .iter()
                .map(|r| r.to_search_rule())
                .collect()
        };
        match self.kind.as_str() {
            "root" => Ok(SearchRule::Root(children()?)),
            "union" => Ok(SearchRule::Union(children()?)),
            "intersect" => Ok(SearchRule::Intersect(children()?)),
            "byte" | "short" | "int" | "long" => {
                let rule = IntegralRule {
                    name: self.name.clone(),
                    value: parse_value_long(&self.value),
                    op: parse_numeric_op(&self.op)?,
                };
                Ok(match self.kind.as_str() {
                    "byte" => SearchRule::Byte(rule),
                    "short" => SearchRule::Short(rule),
                    "int" => SearchRule::Int(rule),
                    _ => SearchRule::Long(rule),
                })
            }
            "float" | "double" => {
                let rule = FloatRule {
                    name: self.name.clone(),
                    value: parse_value_double(&self.value),
                    op: parse_numeric_op(&self.op)?,
                };
                Ok(if self.kind == "float" {
                    SearchRule::Float(rule)
                } else {
                    SearchRule::Double(rule)
                })
            }
            "string" => Ok(SearchRule::Str(StringRule {
                name: self.name.clone(),
                value: self.value.clone(),
                op: parse_string_op(&self.op)?,
            })),
            "wildcard" => Ok(SearchRule::Wildcard(WildcardRule {
                name: self.name.clone(),
                value: self.value.clone(),
                op: parse_wildcard_op(&self.op)?,
            })),
            other => Err(format!("Unknown rule kind: {other}")),
        }
    }
}

// ---------------------------------------------------------------------------
// Replacement tags: wire format → TagNode
// ---------------------------------------------------------------------------

/// Tag de reemplazo (`FindReplace` `_replaceController.Root.Nodes`): un
/// `TagDataNode` creado con `CreateNodeForm` (nombre + value/size) y aplicado
/// con `NamedTagContainer.AddTag(tag, name)`.
///
/// - Escalares/string: `value` (texto; se parsea por tipo, default del tipo
///   si vacío/inválido — fiel a `new TagNodeX()` + edición posterior).
/// - Arrays: `bytes` (elementos little-endian; el frontend rellena de ceros
///   según el `size` del form o usa los bytes editados en el HexEditor).
/// - List/Compound: vacíos (`new TagNodeList(TAG_BYTE)` /
///   `new TagNodeCompound()`); la edición anidada en el árbol de reemplazo
///   es *follow-up* (3d los crea vacíos).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplTag {
    /// `NodeName` del tag.
    pub name: String,
    /// `TagType` numérico (1..=13, sin END).
    pub tag_type: u8,
    /// Texto del valor (escalares/string).
    #[serde(default)]
    pub value: String,
    /// Elementos LE del array (ByteArray/IntArray/ShortArray/LongArray).
    #[serde(default)]
    pub bytes: Vec<u8>,
}

/// Construye el [`TagNode`] de un [`ReplTag`] (fiel a `CreateNodeForm.CreateTag`
/// y a la edición de valor posterior). Los parseos fallidos caen al default
/// del tipo (como `new TagNodeX()`), nunca fallan.
pub fn build_repl_tag(r: &ReplTag) -> Result<TagNode, String> {
    let tt = TagType::from_u8(r.tag_type).ok_or_else(|| "Invalid tag type".to_string())?;
    let tag = match tt {
        TagType::TagByte => TagNode::Byte(r.value.trim().parse::<i8>().unwrap_or(0)),
        TagType::TagShort => TagNode::Short(r.value.trim().parse::<i16>().unwrap_or(0)),
        TagType::TagInt => TagNode::Int(r.value.trim().parse::<i32>().unwrap_or(0)),
        TagType::TagLong => TagNode::Long(r.value.trim().parse::<i64>().unwrap_or(0)),
        TagType::TagFloat => TagNode::Float(r.value.trim().parse::<f32>().unwrap_or(0.0)),
        TagType::TagDouble => TagNode::Double(r.value.trim().parse::<f64>().unwrap_or(0.0)),
        TagType::TagString => TagNode::Str(TagNodeString::new(r.value.clone())),
        TagType::TagByteArray => TagNode::ByteArray(r.bytes.clone()),
        TagType::TagIntArray => TagNode::IntArray(le_chunks::<4, i32>(&r.bytes)),
        TagType::TagShortArray => TagNode::ShortArray(le_chunks::<2, i16>(&r.bytes)),
        TagType::TagLongArray => TagNode::LongArray(le_chunks::<8, i64>(&r.bytes)),
        // `new TagNodeList(TagType.TAG_BYTE)` (CreateNode.cs:107).
        TagType::TagList => TagNode::List(TagNodeList::new(TagType::TagByte)),
        TagType::TagCompound => TagNode::Compound(TagNodeCompound::new()),
        TagType::TagEnd => return Err("Cannot replace with END tag".to_string()),
    };
    Ok(tag)
}

/// Parsea `bytes` como enteros LE de `N` bytes (ignora el residuo parcial).
fn le_chunks<const N: usize, T: FromLeBytes>(bytes: &[u8]) -> Vec<T> {
    bytes
        .as_chunks::<N>()
        .0
        .iter()
        .map(|c| T::from_le(c))
        .collect()
}

trait FromLeBytes {
    fn from_le(c: &[u8]) -> Self;
}
impl FromLeBytes for i32 {
    fn from_le(c: &[u8]) -> Self {
        i32::from_le_bytes([c[0], c[1], c[2], c[3]])
    }
}
impl FromLeBytes for i16 {
    fn from_le(c: &[u8]) -> Self {
        i16::from_le_bytes([c[0], c[1]])
    }
}
impl FromLeBytes for i64 {
    fn from_le(c: &[u8]) -> Self {
        i64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])
    }
}

// ---------------------------------------------------------------------------
// Recolección de matches (puras, testeables)
// ---------------------------------------------------------------------------

/// `NameValueSearchState.TestNode` sobre todo el subárbol de `root`
/// (terminate=false → todos los matches, orden DFS del iterador C#).
///
/// Fiel a C#: `SearchName`/`SearchValue` **siempre** son non-null (el form
/// `Find` entrega el texto crudo, posiblemente vacío), así que se pasan como
/// `Some(..)` — un token vacío matchea nodos *con* nombre pero excluye los
/// nodos sin nombre (list children), igual que `IndexOf(name, "")`.
pub fn collect_nv_matches(
    t: &mut NodeTree,
    root: usize,
    name: &str,
    value: &str,
) -> Vec<usize> {
    let n = name.to_string();
    let v = value.to_string();
    find_nodes(t, root, &|tree, i| name_value_test(tree, i, Some(&n), Some(&v)), false)
}

/// `ContainerRuleSearchState.TestNode` — solo descubre
/// `TagCompoundDataNode` (`node as TagCompoundDataNode`), **no** Root/NbtFile/
/// Schematic/RegionChunk. Recolección completa (terminate=false).
pub fn collect_rule_matches(t: &mut NodeTree, root: usize, rule: &SearchRule) -> Vec<usize> {
    find_nodes(
        t,
        root,
        &|tree, i| {
            if tree.kind(i) != DataNodeKind::Compound {
                return false;
            }
            let mut matched = Vec::new();
            rule.matches(tree, i, &mut matched)
        },
        false,
    )
}

/// `FindReplace.ReplaceCurrent` — sobre el contenedor `container` (debe ser
/// Compound): re-ejecuta `rule.Matches`, borra los matched (si
/// `delete_matched` o su nombre ∈ nombres de reemplazo) y añade cada
/// replacement (`AddTag` salta duplicados en silencio). Devuelve si el
/// contenedor era un Compound (si no, no-op como el cast C#).
pub fn apply_replace(
    t: &mut NodeTree,
    container: usize,
    rule: &SearchRule,
    repls: &[ReplTag],
    delete_matched: bool,
) -> Result<bool, String> {
    // `TagCompoundDataNode node = _currentFindNode as TagCompoundDataNode;
    //  if (node == null) return;`
    if t.kind(container) != DataNodeKind::Compound {
        return Ok(false);
    }
    // `_findController.Root.Matches(node, matches)` (el bool se ignora; se usa
    // la lista).
    let mut matched = Vec::new();
    rule.matches(t, container, &mut matched);

    let replace_names: Vec<String> = repls.iter().map(|r| r.name.clone()).collect();
    // Borrar matched (los índices de arena son estables: delete tombstones).
    for &m in &matched {
        if delete_matched || replace_names.contains(&t.node_name(m).unwrap_or_default()) {
            let _ = t.delete_tag_node(m);
        }
    }
    // Añadir replacements (`AddTag` → duplicado = skip silencioso, Substrate
    // `ContainsKey`). `SyncTag` lo cubre `add_tag` (marca modified + child).
    for r in repls {
        let tag = build_repl_tag(r)?;
        let _ = t.add_tag(container, r.name.clone(), tag);
    }
    Ok(true)
}

/// `FindBlock.Search(node)` — primer chunk que matchea, o `None`.
///
/// - `Directory` → expande + recursa.
/// - `RegionFile` (Anvil) → parsea coords del nombre; skip si `rx/rz` ≠
///   objetivo; si matchean, expande + recursa.
/// - `RegionChunk` → matchea `x == local_x && z == local_z`.
/// - Cualquier otro kind (CubicRegion, NbtFile, …) → `None` (C# cae al
///   `return null` final; el chunk finder solo soporta regiones Anvil).
pub fn search_chunk(
    t: &mut NodeTree,
    node: usize,
    region_x: i32,
    region_z: i32,
    local_x: i32,
    local_z: i32,
) -> Option<usize> {
    // Leer los datos necesarios sin mantener el borrow (expand/children mutan).
    enum Step {
        Recurse,
        Skip,
        Chunk { x: i32, z: i32 },
    }
    let step = {
        match &t.get(node).data {
            NodeData::Directory { .. } => Step::Recurse,
            NodeData::RegionFile { .. } => {
                let name = t.node_path_name(node);
                match anvil_coordinates(&name) {
                    Some((rx, rz)) if rx == region_x && rz == region_z => Step::Recurse,
                    // coords no parsean o no son la región buscada → null
                    _ => Step::Skip,
                }
            }
            NodeData::RegionChunk { x, z, .. } => Step::Chunk { x: *x, z: *z },
            _ => Step::Skip,
        }
    };
    match step {
        Step::Skip => None,
        Step::Chunk { x, z } => {
            if x == local_x && z == local_z {
                Some(node)
            } else {
                None
            }
        }
        Step::Recurse => {
            if !t.get(node).is_expanded {
                let _ = t.expand(node);
            }
            for sub in t.children(node).to_vec() {
                if let Some(r) = search_chunk(t, sub, region_x, region_z, local_x, local_z) {
                    return Some(r);
                }
            }
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Guard de capabilities
// ---------------------------------------------------------------------------

/// `DataNode.CanSearchNode` (flag `SEARCH`): el root de una búsqueda debe
/// poder searchearse (NbtFile/Schematic/Directory/RegionFile/CubicRegion/
/// RegionChunk/Compound vía `container_caps`). El frontend ya lo gatea
/// (menú habilitado); esto es defensa en profundidad.
fn check_search_cap(t: &NodeTree, root: usize) -> Result<(), String> {
    if t.get(root).caps.contains(NodeCapabilities::SEARCH) {
        Ok(())
    } else {
        Err("This node cannot be searched".to_string())
    }
}

// ---------------------------------------------------------------------------
// Comandos: name/value (MainForm)
// ---------------------------------------------------------------------------

/// `MainForm.SearchNode` (Find dialog OK): crea la sesión name/value y
/// devuelve el **primer** match (el `SearchNextNode` inicial). `None` si no
/// hay matches → el frontend muestra "End of results" y la sesión queda null
/// (`SearchEndCallback` la nulla).
///
/// `name`/`value` son el texto crudo de los boxes de `Find.cs` (posiblemente
/// vacíos) — **siempre** se tratan como tokens activos (fiel a C#, ver
/// [`collect_nv_matches`]).
#[tauri::command]
pub fn search_start(
    root: usize,
    name: String,
    value: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<Option<usize>, String> {
    let mut t = tree(&state)?;
    check_search_cap(&t, root)?;
    let matches = collect_nv_matches(&mut t, root, &name, &value);
    let mut st = state.lock().unwrap();
    st.nv_session = Some(SearchSession::new(root, matches));
    match st.nv_session.as_mut().unwrap().next_match() {
        Some(m) => Ok(Some(m)),
        None => {
            st.nv_session = None; // EndCallback nulla _searchState
            Ok(None)
        }
    }
}

/// `MainForm.SearchNextNode`: avanza la sesión name/value. `None` si se
/// agotaron los matches → nulla la sesión (fiel a `SearchEndCallback`) y el
/// frontend muestra "End of results". No-op (`None`) si no hay sesión.
#[tauri::command]
pub fn search_next(state: State<'_, Mutex<AppState>>) -> Result<Option<usize>, String> {
    let mut st = state.lock().unwrap();
    match st.nv_session.as_mut() {
        Some(s) => match s.next_match() {
            Some(m) => Ok(Some(m)),
            None => {
                st.nv_session = None;
                Ok(None)
            }
        },
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// Comandos: reglas (FindReplace)
// ---------------------------------------------------------------------------

/// `FindReplace._buttonFind_Click`: si no hay sesión de reglas, la crea con
/// los matches de `rule` sobre `root` (terminate=false, materializa todo);
/// luego avanza el cursor y devuelve el siguiente match. `None` = "End of
/// Results" (la sesión **persiste** — C# no la nulla al agotarse, solo en
/// `Reset`/cambio de scope — así que cada click sigue dando "End of
/// Results" hasta un reset).
#[tauri::command]
pub fn rule_find(
    root: usize,
    rule: RuleJson,
    state: State<'_, Mutex<AppState>>,
) -> Result<Option<usize>, String> {
    let need_create = state.lock().unwrap().rule_session.is_none();
    if need_create {
        let rule_sr = rule.to_search_rule()?;
        let mut t = tree(&state)?;
        check_search_cap(&t, root)?;
        let matches = collect_rule_matches(&mut t, root, &rule_sr);
        let mut st = state.lock().unwrap();
        st.rule_session = Some(SearchSession::new(root, matches));
    }
    let mut st = state.lock().unwrap();
    match st.rule_session.as_mut() {
        Some(s) => Ok(s.next_match()),
        None => Ok(None),
    }
}

/// `FindReplace.ReplaceCurrent` (botón Replace): aplica el replace al
/// contenedor del último match descubierto (`rule_session.last_found`).
/// Re-ejecuta `rule` sobre el contenedor (fiel a C#, que re-matchinga).
/// `false` si no hay match actual o el contenedor no es un Compound.
#[tauri::command]
pub fn replace_current(
    rule: RuleJson,
    repls: Vec<ReplTag>,
    delete_matched: bool,
    state: State<'_, Mutex<AppState>>,
) -> Result<bool, String> {
    let container = state
        .lock()
        .unwrap()
        .rule_session
        .as_ref()
        .and_then(|s| s.last_found);
    let Some(container) = container else {
        return Ok(false); // `_currentFindNode == null` → no-op
    };
    let rule_sr = rule.to_search_rule()?;
    let mut t = tree_mut(&state)?;
    apply_replace(&mut t, container, &rule_sr, &repls, delete_matched)
}

/// `FindReplace._buttonReplaceAll_Click` + `RunContinuousReplace`: descubre
/// **todos** los compounds matched (terminate=false) y aplica el replace a
/// cada uno. Devuelve cuántos contenedores se procesaron. Nulla la sesión
/// de reglas al final (C# `Reset()`).
#[tauri::command]
pub fn replace_all(
    root: usize,
    rule: RuleJson,
    repls: Vec<ReplTag>,
    delete_matched: bool,
    state: State<'_, Mutex<AppState>>,
) -> Result<usize, String> {
    let rule_sr = rule.to_search_rule()?;
    // Recolección sobre un clone (sin side-effects de expand/collapse en el
    // árbol vivo); los índices de arena son válidos en el árbol vivo.
    let matches = {
        let mut t = tree(&state)?;
        check_search_cap(&t, root)?;
        collect_rule_matches(&mut t, root, &rule_sr)
    };
    let mut t = tree_mut(&state)?;
    let mut count = 0;
    for container in matches {
        if apply_replace(&mut t, container, &rule_sr, &repls, delete_matched)? {
            count += 1;
        }
    }
    state.lock().unwrap().rule_session = None; // RunContinuousReplace → Reset
    Ok(count)
}

// ---------------------------------------------------------------------------
// Comando: chunk finder (FindBlock)
// ---------------------------------------------------------------------------

/// `FindBlock.Search` + `MainForm` OK handler: busca el primer chunk con las
/// coords dadas. `region_x/z` = box de región objetivo (de `_groupX/Z.Region`),
/// `local_x/z` = `_groupX/Z.LocalChunk` (el chunk finder matchea
/// `RegionChunk.X/Z` contra **local** chunk, no global). `None` = "Chunk not
/// found.".
#[tauri::command]
pub fn find_chunk(
    root: usize,
    region_x: i32,
    region_z: i32,
    local_x: i32,
    local_z: i32,
    state: State<'_, Mutex<AppState>>,
) -> Result<Option<usize>, String> {
    let mut t = tree_mut(&state)?;
    check_search_cap(&t, root)?;
    Ok(search_chunk(&mut t, root, region_x, region_z, local_x, local_z))
}

// ---------------------------------------------------------------------------
// Reveal + cancel
// ---------------------------------------------------------------------------

/// Hace visible el nodo `id` expandiendo **todos sus ancestros** en el árbol
/// vivo (la búsqueda corrió sobre un clone, así que el árbol vivo no está
/// expandido). Con `expand_self=true` expande además el nodo (paridad con
/// `ExpandSelectedNode`, usado en el descubrimiento por reglas); con `false`
/// solo lo selecciona (name/value, que solo hace `SelectNode`).
///
/// El frontend llama luego `rebuildVisible()` + `select(id)` + scroll.
#[tauri::command]
pub fn expand_ancestors(
    id: usize,
    expand_self: bool,
    state: State<'_, Mutex<AppState>>,
) -> Result<(), String> {
    let mut t = tree_mut(&state)?;
    let mut cur = id;
    while let Some(p) = t.get(cur).parent {
        if !t.get(p).is_expanded {
            let _ = t.expand(p);
        }
        cur = p;
    }
    if expand_self && !t.get(id).is_expanded {
        let _ = t.expand(id);
    }
    Ok(())
}

/// Cancela las sesiones de búsqueda (name/value + reglas). Equivale al cancel
/// del `CancelSearchForm` (MainForm nulla `_searchState`). El frontend lo
/// llama al cambiar el scope de búsqueda.
#[tauri::command]
pub fn search_cancel(state: State<'_, Mutex<AppState>>) {
    let mut st = state.lock().unwrap();
    st.nv_session = None;
    st.rule_session = None;
}

/// `FindReplace.Reset`: nulla **sólo** la sesión de reglas (FindReplace no
/// comparte `_searchState` con la sesión name/value de MainForm). Se llama al
/// cambiar el scope (breadcrumb del ExplorerBar) y al cerrar el form.
#[tauri::command]
pub fn rule_reset(state: State<'_, Mutex<AppState>>) {
    state.lock().unwrap().rule_session = None;
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn rj(v: serde_json::Value) -> RuleJson {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn rule_json_converts_groups_and_leaves() {
        // Root con una Int y un String anidado en un Union.
        let json = rj(serde_json::json!({
            "kind": "root",
            "rules": [
                { "kind": "union", "rules": [
                    { "kind": "int", "name": "i", "value": "42", "op": "=" },
                    { "kind": "string", "name": "s", "value": "world", "op": "Contains" },
                ]},
                { "kind": "wildcard", "name": "w", "value": "7", "op": "ANY" },
            ]
        }));
        let rule = json.to_search_rule().unwrap();
        match rule {
            SearchRule::Root(rules) => {
                assert_eq!(rules.len(), 2);
                match &rules[0] {
                    SearchRule::Union(children) => {
                        assert_eq!(children.len(), 2);
                        assert!(matches!(&children[0], SearchRule::Int(_)));
                        assert!(matches!(&children[1], SearchRule::Str(_)));
                    }
                    _ => panic!("esperaba Union"),
                }
                assert!(matches!(&rules[1], SearchRule::Wildcard(_)));
            }
            _ => panic!("esperaba Root"),
        }
    }

    #[test]
    fn rule_json_value_parsing() {
        // TagValueAsLong: i64 directo.
        let j = rj(serde_json::json!({"kind": "long", "name": "x", "value": "  100000 ", "op": "="}));
        match j.to_search_rule().unwrap() {
            SearchRule::Long(r) => assert_eq!(r.value, 100_000),
            _ => panic!(),
        }
        // TagValueAsLong: double → (long) trunca hacia cero.
        let j = rj(serde_json::json!({"kind": "int", "name": "x", "value": "3.9", "op": "="}));
        match j.to_search_rule().unwrap() {
            SearchRule::Int(r) => assert_eq!(r.value, 3),
            _ => panic!(),
        }
        let j = rj(serde_json::json!({"kind": "int", "name": "x", "value": "-2.7", "op": "="}));
        match j.to_search_rule().unwrap() {
            SearchRule::Int(r) => assert_eq!(r.value, -2),
            _ => panic!(),
        }
        // parse fail → 0.
        let j = rj(serde_json::json!({"kind": "int", "name": "x", "value": "abc", "op": "="}));
        match j.to_search_rule().unwrap() {
            SearchRule::Int(r) => assert_eq!(r.value, 0),
            _ => panic!(),
        }
        // TagValueAsDouble.
        let j = rj(serde_json::json!({"kind": "float", "name": "f", "value": "1.5", "op": ">"}));
        match j.to_search_rule().unwrap() {
            SearchRule::Float(r) => {
                assert!((r.value - 1.5).abs() < 1e-9);
                assert_eq!(r.op, NumericOperator::GreaterThan);
            }
            _ => panic!(),
        }
        // op ANY.
        let j = rj(serde_json::json!({"kind": "byte", "name": "b", "value": "", "op": "ANY"}));
        match j.to_search_rule().unwrap() {
            SearchRule::Byte(r) => assert_eq!(r.op, NumericOperator::Any),
            _ => panic!(),
        }
    }

    #[test]
    fn rule_json_unknown_op_and_kind() {
        let j = rj(serde_json::json!({"kind": "int", "name": "x", "value": "1", "op": "???"}));
        assert!(j.to_search_rule().is_err());
        let j = rj(serde_json::json!({"kind": "bogus"}));
        assert!(j.to_search_rule().is_err());
    }

    #[test]
    fn repl_tag_builds_every_type() {
        let mk = |tag_type: u8, value: &str, bytes: Vec<u8>| ReplTag {
            name: "n".into(),
            tag_type,
            value: value.into(),
            bytes,
        };
        assert!(matches!(build_repl_tag(&mk(3, "42", vec![])).unwrap(), TagNode::Int(42)));
        // vacío → default del tipo.
        assert!(matches!(build_repl_tag(&mk(3, "", vec![])).unwrap(), TagNode::Int(0)));
        assert!(matches!(build_repl_tag(&mk(1, "x", vec![])).unwrap(), TagNode::Byte(0)));
        assert!(matches!(
            build_repl_tag(&mk(7, "", vec![1, 2, 3])).unwrap(),
            TagNode::ByteArray(b) if b == vec![1, 2, 3]
        ));
        // IntArray LE: 01 00 00 00 = 1, 02 00 00 00 = 2.
        match build_repl_tag(&mk(11, "", vec![1, 0, 0, 0, 2, 0, 0, 0])).unwrap() {
            TagNode::IntArray(v) => assert_eq!(v, vec![1, 2]),
            _ => panic!(),
        }
        // LongArray (TagType 12) LE (8 bytes).
        let mut b = vec![0u8; 8];
        b[0] = 7;
        match build_repl_tag(&mk(12, "", b)).unwrap() {
            TagNode::LongArray(v) => assert_eq!(v, vec![7]),
            _ => panic!(),
        }
        // ShortArray (TagType 13, non-standard) LE (2 bytes).
        match build_repl_tag(&mk(13, "", vec![5, 0])).unwrap() {
            TagNode::ShortArray(v) => assert_eq!(v, vec![5i16]),
            _ => panic!(),
        }
        // residuo parcial ignorado (chunks_exact).
        match build_repl_tag(&mk(11, "", vec![1, 0, 0, 0, 9])).unwrap() {
            TagNode::IntArray(v) => assert_eq!(v, vec![1]),
            _ => panic!(),
        }
        // List → empty con value_type Byte; Compound → empty.
        match build_repl_tag(&mk(9, "", vec![])).unwrap() {
            TagNode::List(l) => assert_eq!(l.value_type(), TagType::TagByte),
            _ => panic!(),
        }
        assert!(matches!(build_repl_tag(&mk(10, "", vec![])).unwrap(), TagNode::Compound(_)));
        // String.
        match build_repl_tag(&mk(8, "hi", vec![])).unwrap() {
            TagNode::Str(s) => assert_eq!(s.data(), "hi"),
            _ => panic!(),
        }
        // tag_type inválido / END → Err.
        assert!(build_repl_tag(&mk(0, "", vec![])).is_err());
        assert!(build_repl_tag(&mk(99, "", vec![])).is_err());
    }

    /// Tree sintético para `search_chunk`: probamos la recursión de
    /// Directory + el skip de nodes sin kind soportado (Root). Los
    /// RegionChunk necesitan un `Arc<Mutex<RegionFile>>` real (cobertura vía
    /// smoke/wine oracle, no unit here).
    #[test]
    fn search_chunk_directory_recursion_and_skip() {
        let mut t = NodeTree::new(nbt_core::tree::node::DataNode::new(
            DataNodeKind::Root,
            nbt_core::tree::node::NodeData::Root {
                name: String::new(),
                display: String::new(),
                tag: TagNodeCompound::new(),
            },
        ));
        let root = t.root();
        // Un directorio vacío bajo root: search_chunk desde root (Root →
        // Step::Skip) → None.
        assert!(search_chunk(&mut t, root, 0, 0, 0, 0).is_none());
        // Un Directory vacío: recursa (sin hijos) → None.
        let dir = t.push(nbt_core::tree::node::DataNode::new(
            DataNodeKind::Directory,
            nbt_core::tree::node::NodeData::Directory {
                path: std::path::PathBuf::from("/nonexistent"),
            },
        ));
        t.add_child(root, dir);
        assert!(search_chunk(&mut t, dir, 0, 0, 0, 0).is_none());
    }
}
