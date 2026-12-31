class C
  def s(x) = nil
  def through_alias(x) = s(x)
  def through_interface(x) = Receiver.new.symbol_value(x)
  def bounded(x) = s(x)
end
