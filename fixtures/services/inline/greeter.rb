class Greeter
  # @rbs @name: String

  #: (String) -> void
  def initialize(name)
    @name = name
  end

  # @rbs greeting: String
  # @rbs return: String
  def greet(greeting)
    "#{greeting}, #{@name}"
  end

  attr_reader :name #: String

  #: () -> Greeter
  def self.default
    new("Steep")
  end
end

Greeter.default

Greeter.new("Steep").greet("Hello")
