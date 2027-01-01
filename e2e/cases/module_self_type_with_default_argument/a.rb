module OfBox
  def read
    value.no_such_method
    value
  end
end

module OfPair
  def read_second
    first.no_such_method
    second.no_such_method
    second
  end
end
