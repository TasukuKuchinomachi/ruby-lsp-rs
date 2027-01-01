class Visitor
  def visit(node)
    node.value.no_such_method
    if node.is_a?(TextNode)
      node.value.no_such_method
    end
    if node.value.is_a?(Integer)
      node.value.no_such_method
      node.value.no_such_method if node.is_a?(TextNode)
    end
    return unless node.child
    node.child.no_such_method
    node.child.value.no_such_method
  end
end
