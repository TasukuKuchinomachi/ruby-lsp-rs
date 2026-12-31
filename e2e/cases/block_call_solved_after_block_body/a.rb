class Timer
  def tuple
    measure("load") { [1, "foo"] }
  end

  def record
    measure("load") { { id: 1, name: nil } }
  end
end

timer = Timer.new

a, b = timer.measure("load") { [1, "foo"] }
a.no_such_method
b.no_such_method

# @type var strings: Array[String]
strings = timer.wrap { "a" }
strings = timer.wrap { 1 }

# @type var optional: Integer?
optional = timer.measure("a") { 1 }
optional.no_such_method

# @type var symbol: Symbol
symbol = timer.bounded { 1 }
symbol = timer.pair(1) { |x| x + 1 }

timer.measure("a") { {} }.no_such_method
timer.wrap { [] }.no_such_method
puts timer.measure("a") { next 1 if rand > 0.5; "b" }.no_such_method
