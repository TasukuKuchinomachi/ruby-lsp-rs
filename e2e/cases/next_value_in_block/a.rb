[1, 2].map { |i| next i.to_s if i > 1; i }.no_such_method

[1, 2].map { |i| next if i > 1; i }.no_such_method

Mapper.new.strings { |i| next i if i > 1; "a" }

Mapper.new.strings { |i| next if i > 1; "a" }

Mapper.new.optional { |i| next if i > 1; "a" }

nested = [1, 2].map do |i|
  [i].each { next :ignored }
  next i.to_s if i > 1
  1.0
end
nested.no_such_method

function = -> (i) {
  # @type var i: Integer
  next :small if i < 1
  "large"
}
function.no_such_method

# @type var typed: ^(Integer) -> String
typed = -> (i) { next i if i > 1; "a" }

[1].each do |i|
  # @type block: Integer
  next "a" if i > 1
  1
end
