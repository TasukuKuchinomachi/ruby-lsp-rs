class A
  def s(x) = nil
  def direct(x) = s(x)
  def through_alias(x) = s(x)
  def through_interface(x) = Receiver.new.symbol_value(x)
  def bounded(x) = s(x)
  def unknown(x) = x.no_such_method
  def unknown_of_array(x) = x.no_such_method
end
