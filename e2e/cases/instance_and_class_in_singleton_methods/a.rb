class Foo
  class << self
    def build
      new.no_such_method
      new
    end

    def klass
      self
    end

    def other
      Class.new
    end

    # @type self: singleton(Foo)
    copy = new
    copy.no_such_method
  end

  def self.create
    1
  end

  def Foo.find
    new
  end

  def copy
    self.class.new
  end
end

class Bar
  def bar
    foo = Foo.new
    def foo.copy
      Bar.new
    end

    foo = nil #: untyped
    def foo.anything(a)
      a.no_such_method
      bar
    end
  end
end

number = 1
def number.succ
  self.no_such_method
  "a"
end
