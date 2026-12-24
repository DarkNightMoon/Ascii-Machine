//! Flow workspace engine: typed node graph, catalogue, validation and cached
//! execution on the same rendering pipeline as Studio.

pub mod catalog;
pub mod exec;
pub mod graph;

pub use catalog::{
    categories, default_params, nodes_in_category, spec as node_spec, NodeSpec, ParamKind,
    ParamSpec, SocketSpec, SocketType, CATALOG,
};
pub use exec::{effect_node_params, Engine, GenJob, NodeError, RunContext, RunResult, Value};
pub use graph::{Edge, Graph, Node, Port, View};
