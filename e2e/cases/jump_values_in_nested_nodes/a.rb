runner = Runner.new

runner.run { [1].map { _1; break 2.0 }; 1 }.no_such_method
runner.run { [1].map { it; break 2.0 }; 1 }.no_such_method
runner.run { until true; break 2.0; end; 1 }.no_such_method
runner.run { begin; break 2.0; end while true; 1 }.no_such_method
runner.run { begin; break 2.0; end until true; 1 }.no_such_method
runner.run { for i in [1]; break :symbol; end; 1 }.no_such_method
runner.run { def helper; break 1; end; 1 }.no_such_method
runner.run { while (break :symbol if rand > 0.5; true); 1; end; 1 }.no_such_method
runner.run { for i in (break :symbol; [1]); 1; end; 1 }.no_such_method

for j in (k = 3)
  break k
end
k.no_such_method

[1].each do |i|
  # @type block: Integer
  for l in 3
    1
  end
  next "a" if i > 1
  1
end
