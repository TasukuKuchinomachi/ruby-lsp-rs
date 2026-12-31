runner = Runner.new

# @type var function: ^(Integer) -> Array[Integer]
function = -> (x) { next [] if x > 1; [1] }

# @type var loop_value: Array[Integer]?
loop_value = for i in [1]
  break []
end

# @type var call_value: Array[Integer] | String
call_value = runner.run { break [] }

runner.identity { |x| break x if rand > 0.5; 1 }.no_such_method

runner.convert { break :symbol if rand > 0.5; 1 }.no_such_method

runner.run do
  # @type break: bot
  break
end

# @type var optional_integers: Array[Integer?]
optional_integers = runner.identity { |x| "a" }
