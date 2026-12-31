runner = Runner.new

[1, 2, 3].each { |i| break i.to_s if i > 1 }.no_such_method

runner.run { break }.no_such_method

runner.run { |i| break i if i > 1; break :one }.no_such_method

runner.generic(1) { |i| break i.to_s if i > 1; i }.no_such_method

runner.twice { break :symbol if rand > 0.5; 1 }.no_such_method

runner.run do |i|
  [1].each { break }
  while true
    break 1.0
  end
  break [i]
end.no_such_method

runner.run do |i|
  # @type break: Symbol
  break i.to_s
end.no_such_method

runner.run do |i|
  # @type break: Symbol
  break
end

# @type var text: String
text = runner.run { break 1 }

result = [1, 2].map do |i|
  break if i > 1
  i.to_s
end
result.size
