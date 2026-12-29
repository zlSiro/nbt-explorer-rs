//! Port de `NBTExplorer.Model.Search.SearchRule` (+ `NBTExplorer.SearchWorker`)
//! — las reglas de búsqueda de tags y el recorrido del árbol.
//!
//! Las reglas C# operan sobre `TagCompoundDataNode` + `List<TagDataNode>`
//! (nodos matcheados). En el arena de [`NodeTree`]: el contenedor es un
//! índice (Compound/Root/NbtFile/Schematic/RegionChunk) y los matcheados son
//! índices de arena (dedup por `contains`, como `matchedNodes.Contains`).
//!
//! Reglas concretas (SearchRule.cs): Union, Intersect, Root, Byte, Short,
//! Int, Long, Float, Double, String, Wildcard. `TagRule.TagType` se setea
//! pero `Matches` no lo consulta: el filtro real es el cast `LookupTag<T>`
//! (variante exacta → si no, `null` → false).
//!
//! [`find_nodes`] = `SearchWorker.FindNode`: expand → `TestNode` (solo
//! `TagDataNode`) → recursión por hijos → collapse si se expandió y no está
//! modificado. `terminate_on_discover` = `TerminateOnDiscover` (el runner C#
//! hace UN `MoveNext` por `Run`, así que el primer descubrimiento corta).
//!
//! [`name_value_test`] = `NameValueSearchState.TestNode`: substring
//! ignore-case sobre `NodeName` / `NodeDisplay`
//! (`CultureInfo.InvariantCulture.CompareInfo.IndexOf(..., IgnoreCase)`).

use crate::tags::node::{TagNode, TagNodeString};
use crate::tree::node::NodeTree;

// ---------------------------------------------------------------------------
// Operadores
// ---------------------------------------------------------------------------

/// `NBTExplorer.Model.Search.NumericOperator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumericOperator {
    #[default]
    Equals,
    NotEquals,
    GreaterThan,
    LessThan,
    Any,
}

impl NumericOperator {
    /// `SearchRule.NumericOpStrings[Operator]`.
    pub fn to_str(&self) -> &'static str {
        match self {
            NumericOperator::Equals => "=",
            NumericOperator::NotEquals => "!=",
            NumericOperator::GreaterThan => ">",
            NumericOperator::LessThan => "<",
            NumericOperator::Any => "ANY",
        }
    }
}

/// `NBTExplorer.Model.Search.StringOperator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StringOperator {
    #[default]
    Equals,
    NotEquals,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    Any,
}

impl StringOperator {
    /// `SearchRule.StringOpStrings[Operator]`.
    pub fn to_str(&self) -> &'static str {
        match self {
            StringOperator::Equals => "=",
            StringOperator::NotEquals => "!=",
            StringOperator::Contains => "Contains",
            StringOperator::NotContains => "Does not Contain",
            StringOperator::StartsWith => "Begins With",
            StringOperator::EndsWith => "Ends With",
            StringOperator::Any => "ANY",
        }
    }
}

/// `NBTExplorer.Model.Search.WildcardOperator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WildcardOperator {
    #[default]
    Equals,
    NotEquals,
    Any,
}

impl WildcardOperator {
    /// `SearchRule.WildcardOpStrings[Operator]`.
    pub fn to_str(&self) -> &'static str {
        match self {
            WildcardOperator::Equals => "=",
            WildcardOperator::NotEquals => "!=",
            WildcardOperator::Any => "ANY",
        }
    }
}

// ---------------------------------------------------------------------------
// Reglas
// ---------------------------------------------------------------------------

/// `IntegralTagRule<T>` (Byte/Short/Int/Long): nombre + valor i64 + operador.
#[derive(Debug, Clone)]
pub struct IntegralRule {
    pub name: String,
    pub value: i64,
    pub op: NumericOperator,
}

/// `FloatTagRule<T>` (Float/Double): nombre + valor f64 + operador.
#[derive(Debug, Clone)]
pub struct FloatRule {
    pub name: String,
    pub value: f64,
    pub op: NumericOperator,
}

/// `StringTagRule`: nombre + valor string + operador.
#[derive(Debug, Clone)]
pub struct StringRule {
    pub name: String,
    pub value: String,
    pub op: StringOperator,
}

/// `WildcardRule`: nombre + valor (parseado por tipo del tag) + operador.
#[derive(Debug, Clone)]
pub struct WildcardRule {
    pub name: String,
    pub value: String,
    pub op: WildcardOperator,
}

/// Port de `SearchRule` ( jerarquía → enum).
#[derive(Debug, Clone)]
pub enum SearchRule {
    /// `UnionRule` — "Match Any".
    Union(Vec<SearchRule>),
    /// `IntersectRule` — "Match All".
    Intersect(Vec<SearchRule>),
    /// `RootRule : IntersectRule` — "Search Rules".
    Root(Vec<SearchRule>),
    /// `ByteTagRule`.
    Byte(IntegralRule),
    /// `ShortTagRule`.
    Short(IntegralRule),
    /// `IntTagRule`.
    Int(IntegralRule),
    /// `LongTagRule`.
    Long(IntegralRule),
    /// `FloatTagRule`.
    Float(FloatRule),
    /// `DoubleTagRule`.
    Double(FloatRule),
    /// `StringTagRule`.
    Str(StringRule),
    /// `WildcardRule`.
    Wildcard(WildcardRule),
}

impl SearchRule {
    /// `SearchRule.NodeDisplay`.
    pub fn node_display(&self) -> String {
        match self {
            SearchRule::Union(_) => "Match Any".to_string(),
            SearchRule::Intersect(_) => "Match All".to_string(),
            SearchRule::Root(_) => "Search Rules".to_string(),
            SearchRule::Byte(r) | SearchRule::Short(r) | SearchRule::Int(r) | SearchRule::Long(r) => {
                let value = if r.op != NumericOperator::Any {
                    r.value.to_string()
                } else {
                    String::new()
                };
                format!("{} {} {}", r.name, r.op.to_str(), value)
            }
            SearchRule::Float(r) | SearchRule::Double(r) => {
                let value = if r.op != NumericOperator::Any {
                    r.value.to_string()
                } else {
                    String::new()
                };
                format!("{} {} {}", r.name, r.op.to_str(), value)
            }
            SearchRule::Str(r) => {
                let value = if r.op != StringOperator::Any {
                    format!("\"{}\"", r.value)
                } else {
                    String::new()
                };
                format!("{} {} {}", r.name, r.op.to_str(), value)
            }
            SearchRule::Wildcard(r) => {
                let value = if r.op != WildcardOperator::Any {
                    r.value.clone()
                } else {
                    String::new()
                };
                format!("{} {} {}", r.name, r.op.to_str(), value)
            }
        }
    }

    /// `SearchRule.CanAddRules` (solo los GroupRule).
    pub fn can_add_rules(&self) -> bool {
        matches!(self, SearchRule::Union(_) | SearchRule::Intersect(_) | SearchRule::Root(_))
    }

    /// `SearchRule.Matches(container, matchedNodes)`.
    pub fn matches(&self, tree: &NodeTree, container: usize, matched: &mut Vec<usize>) -> bool {
        match self {
            SearchRule::Union(rules) | SearchRule::Root(rules) => {
                rules.iter().any(|r| r.matches(tree, container, matched))
            }
            SearchRule::Intersect(rules) => {
                rules.iter().all(|r| r.matches(tree, container, matched))
            }
            SearchRule::Byte(r) => integral_matches(tree, container, r, TypeClass::Byte, matched),
            SearchRule::Short(r) => integral_matches(tree, container, r, TypeClass::Short, matched),
            SearchRule::Int(r) => integral_matches(tree, container, r, TypeClass::Int, matched),
            SearchRule::Long(r) => integral_matches(tree, container, r, TypeClass::Long, matched),
            SearchRule::Float(r) => float_matches(tree, container, r, TypeClass::Float, matched),
            SearchRule::Double(r) => float_matches(tree, container, r, TypeClass::Double, matched),
            SearchRule::Str(r) => string_matches(tree, container, r, matched),
            SearchRule::Wildcard(r) => wildcard_matches(tree, container, r, matched),
        }
    }
}

// ---------------------------------------------------------------------------
// Implementación de Matches
// ---------------------------------------------------------------------------

/// Variante exacta esperada por `LookupTag<T>` (el cast C# `as T`).
#[derive(Debug, Clone, Copy)]
enum TypeClass {
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
}

impl TypeClass {
    fn matches_tag(self, tag: &TagNode) -> bool {
        matches!(
            (self, tag),
            (TypeClass::Byte, TagNode::Byte(_))
                | (TypeClass::Short, TagNode::Short(_))
                | (TypeClass::Int, TagNode::Int(_))
                | (TypeClass::Long, TagNode::Long(_))
                | (TypeClass::Float, TagNode::Float(_))
                | (TypeClass::Double, TagNode::Double(_))
        )
    }
}

/// `SearchRule.GetChild(container, name)` — hijo `TagDataNode` con
/// `NodeName == name` (índice de arena).
fn get_child(tree: &NodeTree, container: usize, name: &str) -> Option<usize> {
    tree.children(container)
        .iter()
        .copied()
        .find(|c| tree.node_name(*c).as_deref() == Some(name))
}

/// Añade a `matchedNodes` si no contiene (fiel al `Contains` de C#).
fn add_matched(matched: &mut Vec<usize>, child: usize) {
    if !matched.contains(&child) {
        matched.push(child);
    }
}

/// `IntegralTagRule<T>.Matches` — `ToTagLong` + operador numérico.
fn integral_matches(
    tree: &NodeTree,
    container: usize,
    rule: &IntegralRule,
    class: TypeClass,
    matched: &mut Vec<usize>,
) -> bool {
    let Some(child) = get_child(tree, container, &rule.name) else {
        return false;
    };
    let Some(tag) = tree.tag_of(child) else {
        return false;
    };
    // LookupTag<T>: el cast `as T` falla si la variante no es la esperada.
    if !class.matches_tag(&tag) {
        return false;
    }
    let value = tag.to_tag_long().unwrap_or_default();
    let ok = match rule.op {
        NumericOperator::Equals => value == rule.value,
        NumericOperator::NotEquals => value != rule.value,
        NumericOperator::GreaterThan => value > rule.value,
        NumericOperator::LessThan => value < rule.value,
        NumericOperator::Any => true,
    };
    if !ok {
        return false;
    }
    add_matched(matched, child);
    true
}

/// `FloatTagRule<T>.Matches` — `ToTagDouble` + operador numérico.
fn float_matches(
    tree: &NodeTree,
    container: usize,
    rule: &FloatRule,
    class: TypeClass,
    matched: &mut Vec<usize>,
) -> bool {
    let Some(child) = get_child(tree, container, &rule.name) else {
        return false;
    };
    let Some(tag) = tree.tag_of(child) else {
        return false;
    };
    if !class.matches_tag(&tag) {
        return false;
    }
    let value = tag.to_tag_double().unwrap_or_default();
    let ok = match rule.op {
        NumericOperator::Equals => value == rule.value,
        NumericOperator::NotEquals => value != rule.value,
        NumericOperator::GreaterThan => value > rule.value,
        NumericOperator::LessThan => value < rule.value,
        NumericOperator::Any => true,
    };
    if !ok {
        return false;
    }
    add_matched(matched, child);
    true
}

/// `StringTagRule.Matches` — `TagNodeString.Data` + operadores de string.
fn string_matches(
    tree: &NodeTree,
    container: usize,
    rule: &StringRule,
    matched: &mut Vec<usize>,
) -> bool {
    let Some(child) = get_child(tree, container, &rule.name) else {
        return false;
    };
    let Some(tag) = tree.tag_of(child) else {
        return false;
    };
    let TagNode::Str(s) = &tag else {
        return false; // LookupTag<TagNodeString>
    };
    let data = s.data();
    let ok = match rule.op {
        StringOperator::Equals => data == rule.value,
        StringOperator::NotEquals => data != rule.value,
        StringOperator::Contains => data.contains(&rule.value),
        StringOperator::NotContains => !data.contains(&rule.value),
        StringOperator::StartsWith => data.starts_with(&rule.value),
        StringOperator::EndsWith => data.ends_with(&rule.value),
        StringOperator::Any => true,
    };
    if !ok {
        return false;
    }
    add_matched(matched, child);
    true
}

/// `WildcardRule.Matches` — parsea `Value` según el tipo del tag
/// (`long.Parse`/`double.Parse`; el `catch { }` de C# → parse fail = false).
fn wildcard_matches(
    tree: &NodeTree,
    container: usize,
    rule: &WildcardRule,
    matched: &mut Vec<usize>,
) -> bool {
    let Some(child) = get_child(tree, container, &rule.name) else {
        return false;
    };
    let Some(tag) = tree.tag_of(child) else {
        return false;
    };
    let ok = match &tag {
        TagNode::Byte(_) | TagNode::Short(_) | TagNode::Int(_) | TagNode::Long(_) => {
            let value = tag.to_tag_long().unwrap_or_default();
            match rule.op {
                // long.Parse(Value) — invariant culture; catch → false.
                // Fiel a C#: el parse SOLO ocurre en Equals/NotEquals
                // (con Any no se parsea nunca).
                WildcardOperator::Equals => {
                    let Ok(parsed) = rule.value.trim().parse::<i64>() else {
                        return false;
                    };
                    parsed == value
                }
                WildcardOperator::NotEquals => {
                    let Ok(parsed) = rule.value.trim().parse::<i64>() else {
                        return false;
                    };
                    parsed != value
                }
                WildcardOperator::Any => true,
            }
        }
        TagNode::Float(_) | TagNode::Double(_) => {
            let value = tag.to_tag_double().unwrap_or_default();
            match rule.op {
                WildcardOperator::Equals => {
                    let Ok(parsed) = rule.value.trim().parse::<f64>() else {
                        return false;
                    };
                    parsed == value
                }
                WildcardOperator::NotEquals => {
                    let Ok(parsed) = rule.value.trim().parse::<f64>() else {
                        return false;
                    };
                    parsed != value
                }
                WildcardOperator::Any => true,
            }
        }
        TagNode::Str(_) => {
            let data = tag.as_str().map(|s: &TagNodeString| s.data()).unwrap_or_default();
            match rule.op {
                WildcardOperator::Equals => rule.value == data,
                WildcardOperator::NotEquals => rule.value != data,
                WildcardOperator::Any => true,
            }
        }
        // Compound/List/arrays: el switch C# no tiene caso → false.
        _ => return false,
    };
    if !ok {
        return false;
    }
    add_matched(matched, child);
    true
}

// ---------------------------------------------------------------------------
// SearchWorker.FindNode + NameValueSearchState.TestNode
// ---------------------------------------------------------------------------

/// `SearchWorker.FindNode` — recorrido DFS con expand/collapse. Devuelve los
/// nodos descubiertos (índices de arena).
///
/// - `test(node)` = `ISearchState.TestNode` (solo se consulta en
///   `TagDataNode`, como el cast C# `node as TagDataNode`).
/// - `terminate_on_discover` = `TerminateOnDiscover`: para en el primer
///   descubrimiento (el `Run` de C# consume UN elemento por llamada).
pub fn find_nodes(
    tree: &mut NodeTree,
    root: usize,
    test: &dyn Fn(&NodeTree, usize) -> bool,
    terminate_on_discover: bool,
) -> Vec<usize> {
    let mut out = Vec::new();
    find_node(tree, root, test, terminate_on_discover, &mut out);
    out
}

fn find_node(
    tree: &mut NodeTree,
    node: usize,
    test: &dyn Fn(&NodeTree, usize) -> bool,
    terminate_on_discover: bool,
    out: &mut Vec<usize>,
) {
    let mut search_expanded = false;
    if !tree.get(node).is_expanded {
        let _ = tree.expand(node);
        search_expanded = true;
    }

    // TagDataNode: TestNode + discover (+ progress callbacks: los maneja la
    // UI Tauri).
    if tree.kind(node).is_tag_type() && test(tree, node) {
        if terminate_on_discover {
            out.push(node);
            return; // yield return + el runner para
        }
        out.push(node);
    }

    let children = tree.children(node).to_vec();
    for sub in children {
        find_node(tree, sub, test, terminate_on_discover, out);
        if terminate_on_discover && !out.is_empty() {
            return;
        }
    }

    if search_expanded
        && !tree.get(node).is_modified() {
            tree.collapse(node);
        }
}

/// `NameValueSearchState.TestNode` — substring ignore-case sobre
/// `NodeName` (si `search_name`) y `NodeDisplay` (si `search_value`).
///
/// Fiel a C#: si `NodeName` es null y hay `search_name` → no matchea; lo
/// mismo con `NodeDisplay`/`search_value`.
pub fn name_value_test(
    tree: &NodeTree,
    i: usize,
    search_name: Option<&str>,
    search_value: Option<&str>,
) -> bool {
    let mut m_name = search_name.is_none();
    if let Some(needle) = search_name {
        if let Some(tag_name) = tree.node_name(i) {
            m_name = index_of_ignore_case(&tag_name, needle);
        }
    }
    let mut m_value = search_value.is_none();
    if let Some(needle) = search_value {
        let tag_value = tree.node_display(i);
        m_value = index_of_ignore_case(&tag_value, needle);
    }
    m_name && m_value
}

/// `CompareInfo.IndexOf(haystack, needle, IgnoreCase) >= 0` aproximado.
fn index_of_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut h = haystack.chars().flat_map(char::to_lowercase);
    let mut n = needle.chars().flat_map(char::to_lowercase);
    // Búsqueda de subsecuencia contigua (contains ignore-case).
    let h_lower: Vec<char> = h.by_ref().collect();
    let n_lower: Vec<char> = n.by_ref().collect();
    if n_lower.is_empty() {
        return true;
    }
    if n_lower.len() > h_lower.len() {
        return false;
    }
    (0..=(h_lower.len() - n_lower.len())).any(|start| {
        h_lower[start..start + n_lower.len()] == n_lower[..]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::node::{TagNodeCompound, TagNodeList, TagNodeString};
    use crate::tags::tag_type::TagType;
    use crate::tree::node::{DataNodeKind, NodeTree};
    use std::path::PathBuf;

    /// compound con: b=1(Byte), i=42(Int), l=100000(Long), f=1.5(Float),
    /// s="hello world"(String), list=[1,2,3](List<Int>), c={x=7}(Compound).
    /// `name` evita la colisión de temp dirs entre tests en paralelo.
    fn build_tree(name: &str) -> (NodeTree, usize, PathBuf) {
        let dir = std::env::temp_dir().join("nbt-core-search").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let mut list = TagNodeList::new(TagType::TagInt);
        list.add(TagNode::Int(1)).unwrap();
        list.add(TagNode::Int(2)).unwrap();
        list.add(TagNode::Int(3)).unwrap();
        let mut c = TagNodeCompound::new();
        c.insert("x", TagNode::Int(7));
        let mut root = TagNodeCompound::new();
        root.insert("b", TagNode::Byte(1));
        root.insert("i", TagNode::Int(42));
        root.insert("l", TagNode::Long(100_000));
        root.insert("f", TagNode::Float(1.5));
        root.insert("s", TagNode::Str(TagNodeString::new("hello world")));
        root.insert("list", TagNode::List(list));
        root.insert("c", TagNode::Compound(c));

        let path = dir.join("test.dat");
        let tree = crate::tags::io::NbtTree::with_root(root, "");
        crate::sources::nbt_file::NbtFile::new(&path)
            .save_with(&tree, crate::sources::nbt_file::CompressionType::GZip)
            .unwrap();

        let mut nt = NodeTree::open_file(&path).unwrap();
        let r = nt.root();
        nt.expand(r).unwrap();
        (nt, r, dir)
    }

    fn child(tree: &NodeTree, parent: usize, name: &str) -> usize {
        *tree
            .children(parent)
            .iter()
            .find(|c| tree.node_name(**c).as_deref() == Some(name))
            .unwrap()
    }

    #[test]
    fn integral_rules() {
        let (tree, r, dir) = build_tree("integral_rules");
        let i = child(&tree, r, "i");
        let b = child(&tree, r, "b");

        // Int 42 = 42 → match
        let rule = SearchRule::Int(IntegralRule {
            name: "i".into(),
            value: 42,
            op: NumericOperator::Equals,
        });
        let mut matched = Vec::new();
        assert!(rule.matches(&tree, r, &mut matched));
        assert_eq!(matched, vec![i]);

        // Int 42 > 40 → match; < 40 → no
        let rule = SearchRule::Int(IntegralRule { name: "i".into(), value: 40, op: NumericOperator::GreaterThan });
        assert!(rule.matches(&tree, r, &mut Vec::new()));
        let rule = SearchRule::Int(IntegralRule { name: "i".into(), value: 40, op: NumericOperator::LessThan });
        assert!(!rule.matches(&tree, r, &mut Vec::new()));

        // Byte rule sobre "i" (Int): el cast LookupTag<TagNodeByte> falla → false
        let rule = SearchRule::Byte(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Equals });
        assert!(!rule.matches(&tree, r, &mut Vec::new()));
        // Byte rule sobre "b" → match
        let rule = SearchRule::Byte(IntegralRule { name: "b".into(), value: 1, op: NumericOperator::Equals });
        let mut matched = Vec::new();
        assert!(rule.matches(&tree, r, &mut matched));
        assert_eq!(matched, vec![b]);

        // Long
        let rule = SearchRule::Long(IntegralRule { name: "l".into(), value: 100_000, op: NumericOperator::Equals });
        assert!(rule.matches(&tree, r, &mut Vec::new()));

        // Any
        let rule = SearchRule::Int(IntegralRule { name: "i".into(), value: 0, op: NumericOperator::Any });
        let mut matched = Vec::new();
        assert!(rule.matches(&tree, r, &mut matched));
        assert_eq!(matched, vec![i]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn float_and_string_rules() {
        let (tree, r, dir) = build_tree("float_and_string_rules");

        let rule = SearchRule::Float(FloatRule { name: "f".into(), value: 1.5, op: NumericOperator::Equals });
        assert!(rule.matches(&tree, r, &mut Vec::new()));
        let rule = SearchRule::Float(FloatRule { name: "f".into(), value: 2.0, op: NumericOperator::GreaterThan });
        assert!(!rule.matches(&tree, r, &mut Vec::new()));

        let s = child(&tree, r, "s");
        let rule = SearchRule::Str(StringRule { name: "s".into(), value: "world".into(), op: StringOperator::Contains });
        let mut matched = Vec::new();
        assert!(rule.matches(&tree, r, &mut matched));
        assert_eq!(matched, vec![s]);

        let rule = SearchRule::Str(StringRule { name: "s".into(), value: "HELLO".into(), op: StringOperator::StartsWith });
        // C# StartsWith es ordinal (case-sensitive) → "hello world" no empieza por "HELLO"
        assert!(!rule.matches(&tree, r, &mut Vec::new()));
        let rule = SearchRule::Str(StringRule { name: "s".into(), value: "hello".into(), op: StringOperator::StartsWith });
        assert!(rule.matches(&tree, r, &mut Vec::new()));

        let rule = SearchRule::Str(StringRule { name: "s".into(), value: "hello".into(), op: StringOperator::EndsWith });
        assert!(!rule.matches(&tree, r, &mut Vec::new()));
        let rule = SearchRule::Str(StringRule { name: "s".into(), value: "world".into(), op: StringOperator::EndsWith });
        assert!(rule.matches(&tree, r, &mut Vec::new()));

        let rule = SearchRule::Str(StringRule { name: "s".into(), value: "x".into(), op: StringOperator::NotContains });
        assert!(rule.matches(&tree, r, &mut Vec::new()));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wildcard_rules() {
        let (tree, r, dir) = build_tree("wildcard_rules");

        // Wildcard sobre Int
        let rule = SearchRule::Wildcard(WildcardRule { name: "i".into(), value: "42".into(), op: WildcardOperator::Equals });
        assert!(rule.matches(&tree, r, &mut Vec::new()));
        let rule = SearchRule::Wildcard(WildcardRule { name: "i".into(), value: "43".into(), op: WildcardOperator::Equals });
        assert!(!rule.matches(&tree, r, &mut Vec::new()));
        // parse fail → catch → false
        let rule = SearchRule::Wildcard(WildcardRule { name: "i".into(), value: "abc".into(), op: WildcardOperator::Equals });
        assert!(!rule.matches(&tree, r, &mut Vec::new()));

        // Wildcard sobre String
        let rule = SearchRule::Wildcard(WildcardRule { name: "s".into(), value: "hello world".into(), op: WildcardOperator::Equals });
        assert!(rule.matches(&tree, r, &mut Vec::new()));

        // Wildcard sobre Float
        let rule = SearchRule::Wildcard(WildcardRule { name: "f".into(), value: "1.5".into(), op: WildcardOperator::Equals });
        assert!(rule.matches(&tree, r, &mut Vec::new()));

        // Wildcard sobre Compound → false (sin caso en el switch)
        let rule = SearchRule::Wildcard(WildcardRule { name: "c".into(), value: "1".into(), op: WildcardOperator::Equals });
        assert!(!rule.matches(&tree, r, &mut Vec::new()));

        // Any
        let rule = SearchRule::Wildcard(WildcardRule { name: "i".into(), value: "".into(), op: WildcardOperator::Any });
        assert!(rule.matches(&tree, r, &mut Vec::new()));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn group_rules_and_display() {
        let (tree, r, dir) = build_tree("group_rules_and_display");

        let i = child(&tree, r, "i");
        let s = child(&tree, r, "s");

        // Union: i=42 OR b=2 → match (i)
        let union = SearchRule::Union(vec![
            SearchRule::Int(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Equals }),
            SearchRule::Byte(IntegralRule { name: "b".into(), value: 2, op: NumericOperator::Equals }),
        ]);
        let mut matched = Vec::new();
        assert!(union.matches(&tree, r, &mut matched));
        assert_eq!(matched, vec![i]);

        // Intersect: i=42 AND b=2 → no
        let inter = SearchRule::Intersect(vec![
            SearchRule::Int(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Equals }),
            SearchRule::Byte(IntegralRule { name: "b".into(), value: 2, op: NumericOperator::Equals }),
        ]);
        assert!(!inter.matches(&tree, r, &mut Vec::new()));
        // Intersect: i=42 AND s contains world → ambos
        let inter = SearchRule::Intersect(vec![
            SearchRule::Int(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Equals }),
            SearchRule::Str(StringRule { name: "s".into(), value: "world".into(), op: StringOperator::Contains }),
        ]);
        let mut matched = Vec::new();
        assert!(inter.matches(&tree, r, &mut matched));
        assert_eq!(matched, vec![i, s]);

        // RootRule
        let root_rule = SearchRule::Root(vec![
            SearchRule::Int(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Equals }),
        ]);
        assert!(root_rule.matches(&tree, r, &mut Vec::new()));

        // Displays
        assert_eq!(union.node_display(), "Match Any");
        assert_eq!(inter.node_display(), "Match All");
        assert_eq!(root_rule.node_display(), "Search Rules");
        assert!(union.can_add_rules() && inter.can_add_rules() && root_rule.can_add_rules());
        assert!(!SearchRule::Int(IntegralRule { name: "i".into(), value: 1, op: NumericOperator::Equals }).can_add_rules());

        let rule = SearchRule::Int(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Equals });
        assert_eq!(rule.node_display(), "i = 42");
        let rule = SearchRule::Int(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Any });
        assert_eq!(rule.node_display(), "i ANY ");
        let rule = SearchRule::Str(StringRule { name: "s".into(), value: "x".into(), op: StringOperator::Contains });
        assert_eq!(rule.node_display(), "s Contains \"x\"");
        let rule = SearchRule::Str(StringRule { name: "s".into(), value: "x".into(), op: StringOperator::NotContains });
        assert_eq!(rule.node_display(), "s Does not Contain \"x\"");
        let rule = SearchRule::Wildcard(WildcardRule { name: "i".into(), value: "1".into(), op: WildcardOperator::Equals });
        assert_eq!(rule.node_display(), "i = 1");

        // dedup: la misma regla dos veces → un solo match
        let dup = SearchRule::Union(vec![
            SearchRule::Int(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Equals }),
            SearchRule::Int(IntegralRule { name: "i".into(), value: 42, op: NumericOperator::Equals }),
        ]);
        let mut matched = Vec::new();
        assert!(dup.matches(&tree, r, &mut matched));
        assert_eq!(matched, vec![i]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_nodes_name_value() {
        let (mut tree, r, dir) = build_tree("find_nodes_name_value");

        // search "world" en NodeDisplay → "s: hello world"
        let found = find_nodes(&mut tree, r, &|t, i| name_value_test(t, i, None, Some("world")), false);
        assert_eq!(found.len(), 1);
        assert_eq!(tree.node_name(found[0]).as_deref(), Some("s"));

        // search name "c" ignore-case → solo nodos cuyo PROPIO nombre
        // contiene "c" (TestNode no mira a los hijos)
        let found = find_nodes(&mut tree, r, &|t, i| name_value_test(t, i, Some("C"), None), false);
        let names: Vec<String> = found.iter().map(|c| tree.node_name(*c).unwrap_or_default()).collect();
        assert_eq!(names, vec!["c"]);
        // "ist" → "list"
        let found = find_nodes(&mut tree, r, &|t, i| name_value_test(t, i, Some("ist"), None), false);
        let names: Vec<String> = found.iter().map(|c| tree.node_name(*c).unwrap_or_default()).collect();
        assert_eq!(names, vec!["list"]);

        // terminate_on_discover → primero
        let found = find_nodes(&mut tree, r, &|t, i| name_value_test(t, i, None, Some("hello")), true);
        assert_eq!(found.len(), 1);

        // collapse: find_nodes colapsa los nodos QUE ÉL expandió (no
        // modificados); el root ya estaba expandido antes → se queda.
        let c = child(&tree, r, "c");
        assert!(!tree.get(c).is_expanded);
        assert!(tree.get(r).is_expanded);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_tag_type() {
        assert!(DataNodeKind::Compound.is_tag_type());
        assert!(DataNodeKind::List.is_tag_type());
        assert!(DataNodeKind::Str.is_tag_type());
        assert!(!DataNodeKind::NbtFile.is_tag_type());
        assert!(!DataNodeKind::Directory.is_tag_type());
        assert!(!DataNodeKind::Root.is_tag_type());
        assert!(!DataNodeKind::RegionChunk.is_tag_type());
    }
}