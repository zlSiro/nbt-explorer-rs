//! Port de `NBTExplorer.Model.NbtPath` (+ `FilterExpressionParser.cs`) —
//! rutas NBT y expansión de expresiones de filtro.
//!
//! - [`NbtPathEnumerator`] (vivo en C#: `IEnumerable<DataNode>`) vive en
//!   [`crate::tree::nbt_path`] y se re-exporta aquí; opera sobre el arena
//!   [`NodeTree`](crate::tree::node::NodeTree) en vez de crear un
//!   `DirectoryDataNode` suelto.
//! - [`NbtPath`]: en el checkout solo es vivo el ctor interno
//!   (`internal NbtPath(List<DataNode>)`); `Path`/`RootNode`/`TargetNode`/
//!   `Open` están comentados. Se porta la parte viva + los accessors.
//! - [`filter_expression_convert`] = `FilterExpressionConverter.Convert`
//!   (shunting-yard sobre tokens `equal/greater/less/contains/begins/ends`,
//!   `not`, `and/or`, `(`/`)`). En el checkout solo lo referencia el
//!   `FilterExpressionParser.Parse` **comentado** (código muerto), pero se
//!   porta por paridad.
//!
//! Nota de fidelidad: el inner `while` de C# no tiene `break` — si
//! `Precedence(token) <= Precedence(top)` con top operator, el bucle
//! itera para siempre (bug latente del código muerto: `a equal b and …`
//! cuelga). El port añade el `break` estándar del shunting-yard.

use std::collections::VecDeque;

use crate::error::{NbtError, Result};

pub use crate::tree::nbt_path::NbtPathEnumerator;

/// Port de `NbtPath` (parte viva: la lista de nodos).
#[derive(Debug, Clone, Default)]
pub struct NbtPath {
    nodes: Vec<usize>,
}

impl NbtPath {
    /// `internal NbtPath(List<DataNode> nodes)` — índices de arena.
    pub fn new(nodes: Vec<usize>) -> Self {
        Self { nodes }
    }

    pub fn nodes(&self) -> &[usize] {
        &self.nodes
    }

    /// `RootNode` — el primer nodo (None si vacío).
    pub fn root_node(&self) -> Option<usize> {
        self.nodes.first().copied()
    }

    /// `TargetNode` — el último nodo (None si vacío).
    pub fn target_node(&self) -> Option<usize> {
        self.nodes.last().copied()
    }
}

/// Grupos de operadores de `FilterExpressionConverter.OperatorGroups`
/// (índice = precedencia: menor = más fuerte).
const OPERATOR_GROUPS: [&[&str]; 3] = [
    &["equal", "greater", "less", "contains", "begins", "ends"],
    &["not"],
    &["and", "or"],
];

fn is_operator(token: &str) -> bool {
    OPERATOR_GROUPS.iter().any(|g| g.contains(&token))
}

fn precedence(op: &str) -> i32 {
    OPERATOR_GROUPS
        .iter()
        .position(|g| g.contains(&op))
        .map(|i| i as i32)
        .unwrap_or(i32::MAX)
}

fn is_group_start(token: &str) -> bool {
    token == "("
}

fn is_group_end(token: &str) -> bool {
    token == ")"
}

/// `FilterExpressionConverter.Convert(tokens)` — shunting-yard a notación
/// polaca inversa.
pub fn filter_expression_convert(tokens: &[String]) -> Result<Vec<String>> {
    let mut queue: VecDeque<String> = tokens.iter().cloned().collect();
    let mut output: Vec<String> = Vec::new();
    let mut op_stack: Vec<String> = Vec::new();

    while let Some(token) = queue.pop_front() {
        if is_group_start(&token) {
            op_stack.push(token);
        } else if is_group_end(&token) {
            while let Some(top) = op_stack.last() {
                if is_group_start(top) {
                    break;
                }
                output.push(op_stack.pop().unwrap());
            }
            if op_stack.is_empty() {
                return Err(NbtError::msg("Mismatched grouping"));
            }
            op_stack.pop();
        } else if is_operator(&token) {
            // El C# no tiene break: si `Precedence(token) <=
            // Precedence(top)` con top operator, el bucle itera para
            // siempre (bug latente — `Convert` solo lo llama el
            // `FilterExpressionParser.Parse` comentado). Aquí se corrige
            // con el `break` estándar del shunting-yard: cuando el top
            // liga o gana al entrante, ya no hay nada que despejar.
            while let Some(top) = op_stack.last() {
                if !is_operator(top) {
                    break;
                }
                if precedence(&token) > precedence(top) {
                    output.push(op_stack.pop().unwrap());
                } else {
                    break;
                }
            }
            op_stack.push(token);
        } else {
            output.push(token);
        }
    }

    while let Some(top) = op_stack.pop() {
        if is_group_start(&top) {
            return Err(NbtError::msg("Mismatched grouping"));
        }
        output.push(top);
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn convert_simple() {
        // a equal b and c equal d → a b equal c d equal and
        let out = filter_expression_convert(&toks(&["a", "equal", "b", "and", "c", "equal", "d"])).unwrap();
        assert_eq!(out, toks(&["a", "b", "equal", "c", "d", "equal", "and"]));
    }

    #[test]
    fn convert_precedence() {
        // and es más débil (precedencia 2) que equal (0):
        // a equal b or c equal d → a b equal c d equal or
        let out = filter_expression_convert(&toks(&["a", "equal", "b", "or", "c", "equal", "d"])).unwrap();
        assert_eq!(out, toks(&["a", "b", "equal", "c", "d", "equal", "or"]));
    }

    #[test]
    fn convert_grouping() {
        // ( a or b ) and c → a b or c and
        let out = filter_expression_convert(&toks(&["(", "a", "or", "b", ")", "and", "c"])).unwrap();
        assert_eq!(out, toks(&["a", "b", "or", "c", "and"]));
    }

    #[test]
    fn convert_mismatched() {
        assert!(filter_expression_convert(&toks(&["a", "equal", ")"])).is_err());
        assert!(filter_expression_convert(&toks(&["(", "a"])).is_err());
    }

    #[test]
    fn convert_same_precedence() {
        // "a and b and c" → a b c and and (el C# cuelga aquí: bug latente)
        let out = filter_expression_convert(&toks(&["a", "and", "b", "and", "c"])).unwrap();
        assert_eq!(out, toks(&["a", "b", "c", "and", "and"]));
    }

    #[test]
    fn nbt_path_accessors() {
        let path = NbtPath::new(vec![3, 7, 9]);
        assert_eq!(path.root_node(), Some(3));
        assert_eq!(path.target_node(), Some(9));
        assert_eq!(NbtPath::default().root_node(), None);
    }
}