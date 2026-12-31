module Parser
  class Foo
    def comment
      1
    end
  end
end

foo = Parser::Foo.new
foo.comment.no_such_method
foo.comments([], ::Library::Comment.new).no_such_method
foo.item.no_such_method
foo.no_such_method
Parser::LIMIT.no_such_method

# @type var missing: Missing
missing = 1
missing.no_such_method
