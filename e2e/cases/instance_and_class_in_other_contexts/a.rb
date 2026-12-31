class Foo
end

class Bar
  def annotated
    foo = Foo.new

    def foo.other
      other = nil #: instance
      other.copy
    end

    def foo.copy
      # @type return: Bar
      nil #: untyped
    end

    def foo.give(other)
      # @type var other: Bar
      other
    end

    def foo.forward(...)
      target(...)
    end
  end

  def of_receiver
    foo = Foo.new
    class << foo
      copied = nil #: instance
      copied.no_such_method
    end
  end

  def in_block
    [1].each do
      # @implements Foo
      copied = nil #: instance
      copied.no_such_method
    end
  end
end

class Box
  def copy
    copied = nil #: instance
    copied.no_such_method
    copied
  end

  def self.make
    made = nil #: instance
    made.no_such_method
    made
  end
end

module Mod
  def self.make
    made = nil #: instance
    made.no_such_method
    1
  end
end
