use ruby_prism::Node;
use serde_json::{Value, json};

use super::{RequestContext, RequestResult, TextDocumentPositionParams, parse_params};
use crate::prism::{constant_id_name, node_slice};

const DEFINITION_NODE_TYPES: &[&str] = &["ClassNode", "ModuleNode", "SingletonClassNode", "DefNode"];

pub fn handle(context: &mut RequestContext<'_>, params: Value) -> RequestResult {
    let params: TextDocumentPositionParams = parse_params(params)?;
    let document = context.store.get(&params.text_document.uri)?;
    if !document.is_ruby() {
        return Ok(Value::Null);
    }

    let parsed = document.parse();
    let node_context = parsed.locate_node(params.position, DEFINITION_NODE_TYPES)?;
    match enclosing_definition(&node_context.nesting_nodes).qualified_name() {
        None => Ok(Value::Null),
        Some(qualified_name) => Ok(json!({ "name": qualified_name })),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum EnclosingDefinition {
    TopLevel,
    Namespace {
        namespace: Vec<String>,
    },
    SingletonClass {
        namespace: Vec<String>,
    },
    InstanceMethod {
        namespace: Vec<String>,
        method_name: String,
    },
    SingletonMethod {
        namespace: Vec<String>,
        method_name: String,
    },
}

impl EnclosingDefinition {
    fn qualified_name(&self) -> Option<String> {
        match self {
            EnclosingDefinition::TopLevel => None,
            EnclosingDefinition::Namespace { namespace } | EnclosingDefinition::SingletonClass { namespace } => {
                Some(namespace.join("::"))
            }
            EnclosingDefinition::InstanceMethod { namespace, method_name } => {
                Some(format!("{}#{method_name}", receiver_name(namespace)))
            }
            EnclosingDefinition::SingletonMethod { namespace, method_name } => {
                Some(format!("{}.{method_name}", receiver_name(namespace)))
            }
        }
    }

    fn namespace(&self) -> &[String] {
        match self {
            EnclosingDefinition::TopLevel => &[],
            EnclosingDefinition::Namespace { namespace }
            | EnclosingDefinition::SingletonClass { namespace }
            | EnclosingDefinition::InstanceMethod { namespace, .. }
            | EnclosingDefinition::SingletonMethod { namespace, .. } => namespace,
        }
    }
}

fn receiver_name(namespace: &[String]) -> String {
    if namespace.is_empty() {
        return "Object".to_string();
    }
    namespace.join("::")
}

fn enclosing_definition(nesting_nodes: &[Node<'_>]) -> EnclosingDefinition {
    nesting_nodes
        .iter()
        .fold(EnclosingDefinition::TopLevel, |outer_definition, node| {
            definition_within(outer_definition, node)
        })
}

fn definition_within(outer_definition: EnclosingDefinition, node: &Node<'_>) -> EnclosingDefinition {
    if let Some(class) = node.as_class_node() {
        return EnclosingDefinition::Namespace {
            namespace: nested_namespace(outer_definition.namespace(), &node_slice(&class.constant_path())),
        };
    }
    if let Some(module) = node.as_module_node() {
        return EnclosingDefinition::Namespace {
            namespace: nested_namespace(outer_definition.namespace(), &node_slice(&module.constant_path())),
        };
    }
    if node.as_singleton_class_node().is_some() {
        return EnclosingDefinition::SingletonClass {
            namespace: outer_definition.namespace().to_vec(),
        };
    }
    let Some(definition) = node.as_def_node() else {
        return outer_definition;
    };

    let namespace = outer_definition.namespace().to_vec();
    let method_name = constant_id_name(&definition.name());
    let defines_singleton_method =
        definition.receiver().is_some() || matches!(outer_definition, EnclosingDefinition::SingletonClass { .. });
    if defines_singleton_method {
        return EnclosingDefinition::SingletonMethod { namespace, method_name };
    }
    EnclosingDefinition::InstanceMethod { namespace, method_name }
}

fn nested_namespace(outer_namespace: &[String], constant_path: &str) -> Vec<String> {
    if let Some(top_level_path) = constant_path.strip_prefix("::") {
        return top_level_path.split("::").map(str::to_string).collect();
    }
    outer_namespace
        .iter()
        .cloned()
        .chain(constant_path.split("::").map(str::to_string))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node_context;

    fn qualified_name_at(source: &str, needle: &str) -> Option<String> {
        let offset = source.find(needle).expect("needle is in the source");
        let parse_result = ruby_prism::parse(source.as_bytes());
        let root = parse_result.node();
        let node_context = node_context::locate(&root, offset, DEFINITION_NODE_TYPES);
        enclosing_definition(&node_context.nesting_nodes).qualified_name()
    }

    const SOURCE: &str = r#"
module Hoge
  class Fuga::Piyo
    LIMIT = 1

    def hello
      :instance_method
    end

    def self.build
      :singleton_method_with_self
    end

    class << self
      :singleton_class_body

      def create
        :singleton_method_in_singleton_class
      end
    end

    included do
      def from_block
        :method_in_block
      end
    end

    class ::TopLevel
      :top_level_class_body
    end
  end
end

def script_method
  :top_level_method
end

:top_level_expression
"#;

    #[test]
    fn names_instance_method() {
        assert_eq!(
            qualified_name_at(SOURCE, ":instance_method"),
            Some("Hoge::Fuga::Piyo#hello".to_string())
        );
    }

    #[test]
    fn names_singleton_method() {
        assert_eq!(
            qualified_name_at(SOURCE, ":singleton_method_with_self"),
            Some("Hoge::Fuga::Piyo.build".to_string())
        );
        assert_eq!(
            qualified_name_at(SOURCE, ":singleton_method_in_singleton_class"),
            Some("Hoge::Fuga::Piyo.create".to_string())
        );
    }

    #[test]
    fn names_namespace_outside_methods() {
        assert_eq!(qualified_name_at(SOURCE, "LIMIT"), Some("Hoge::Fuga::Piyo".to_string()));
        assert_eq!(
            qualified_name_at(SOURCE, ":singleton_class_body"),
            Some("Hoge::Fuga::Piyo".to_string())
        );
        assert_eq!(qualified_name_at(SOURCE, "Piyo"), Some("Hoge::Fuga::Piyo".to_string()));
    }

    #[test]
    fn names_method_defined_in_block() {
        assert_eq!(
            qualified_name_at(SOURCE, ":method_in_block"),
            Some("Hoge::Fuga::Piyo#from_block".to_string())
        );
    }

    #[test]
    fn names_class_declared_from_top_level() {
        assert_eq!(
            qualified_name_at(SOURCE, ":top_level_class_body"),
            Some("TopLevel".to_string())
        );
    }

    #[test]
    fn names_top_level_method_as_object_method() {
        assert_eq!(
            qualified_name_at(SOURCE, ":top_level_method"),
            Some("Object#script_method".to_string())
        );
    }

    #[test]
    fn names_nothing_at_top_level() {
        assert_eq!(qualified_name_at(SOURCE, ":top_level_expression"), None);
    }
}
