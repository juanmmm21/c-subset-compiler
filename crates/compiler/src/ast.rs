//! El árbol de una función. Se vacía al empezar cada una.

use crate::arena::Arena;
use crate::types::TypeId;

/// La posición de un nodo. El cero no es ninguno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NodeId(u16);

impl NodeId {
    pub const NOTHING: NodeId = NodeId(0);
}

/// Las que faltan se escriben con estas: `a > b` es `b < a`, y `-a` es `0 - a`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    And,
    Or,
    Xor,
    ShiftLeft,
    ShiftRight,
    Equal,
    NotEqual,
    Less,
    LessEqual,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum NodeKind {
    Nothing,

    /// También las direcciones de lo global, que se saben desde el principio.
    Number(i64),
    Variable(u16),
    /// La dirección de una variable, más un tanto.
    VariableAddress(u16, i32),
    /// Lo que hay en una dirección.
    Deref(NodeId),
    Binary(Operation, NodeId, NodeId),
    Convert(NodeId),
    And(NodeId, NodeId),
    Or(NodeId, NodeId),
    Conditional(NodeId, NodeId, NodeId),
    Comma(NodeId, NodeId),
    Assign(NodeId, NodeId),
    /// Cambia lo que hay en una dirección calculándola una sola vez. Vale lo que queda.
    Update(NodeId, NodeId),
    /// Igual, pero vale lo que había.
    UpdateAfter(NodeId, NodeId),
    /// Dentro de un `Update`, lo que había en esa dirección.
    Held(NodeId),
    /// Una variable antes de esa asignación, que se hace después.
    Before(NodeId, NodeId),
    /// Una función y el primero de sus argumentos.
    Call(u16, NodeId),
    SystemCall(NodeId),
    Argument(NodeId, NodeId),
    /// Dónde están los argumentos que no tienen nombre.
    RestArguments,

    Sequence(NodeId, NodeId),
    Expression(NodeId),
    /// Pone a cero una variable entera.
    Clear(u16),
    If(NodeId, NodeId, NodeId),
    /// Condición, cuerpo y paso.
    Loop(NodeId, NodeId, NodeId),
    /// Cuerpo y condición.
    LoopOnce(NodeId, NodeId),
    /// Valor, cuerpo y su número.
    Switch(NodeId, NodeId, u16),
    Case(u16),
    Break,
    Continue,
    Return(NodeId),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub kind: NodeKind,
    pub of: TypeId,
    pub position: u32,
    /// Cuántos niveles tiene debajo: recorrerlo gasta pila.
    pub height: u8,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Variable {
    pub of: TypeId,
    /// Alguien quiere su dirección, o no cabe en un registro.
    pub is_in_memory: bool,
    /// Cuánto se usa, contando más lo que está dentro de bucles.
    pub weight: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Case {
    pub switch: u16,
    /// Nada en `default`.
    pub value: Option<i64>,
}

pub(crate) struct Body {
    pub nodes: Arena<Node, 6144>,
    /// Las primeras son los parámetros.
    pub variables: Arena<Variable, 256>,
    pub cases: Arena<Case, 512>,
    pub parameters: usize,
    pub is_variadic: bool,
    /// Si se llega al final sin `return`, devuelve cero.
    pub is_main: bool,
}

impl Body {
    pub const fn new() -> Body {
        Body {
            nodes: Arena::new(Node {
                kind: NodeKind::Nothing,
                of: TypeId::VOID,
                position: 0,
                height: 0,
            }),
            variables: Arena::new(Variable {
                of: TypeId::VOID,
                is_in_memory: false,
                weight: 0,
            }),
            cases: Arena::new(Case {
                switch: 0,
                value: None,
            }),
            parameters: 0,
            is_variadic: false,
            is_main: false,
        }
    }

    pub fn get(&self, id: NodeId) -> Node {
        self.nodes[usize::from(id.0)]
    }

    pub fn id(position: usize) -> NodeId {
        NodeId(position as u16)
    }

    pub fn raise(&mut self, id: NodeId, height: u8) {
        let node = &mut self.nodes[usize::from(id.0)];
        node.height = node.height.max(height);
    }

    pub fn replace(&mut self, id: NodeId, kind: NodeKind) {
        self.nodes[usize::from(id.0)].kind = kind;
    }
}
