module ClassMethods
  def find_or_raise(id)
    find(id).no_such_method
    klass.no_such_method
    name.no_such_method
    no_such_method
    find(id)
  end
end

User.find_or_raise(1).no_such_method
User.fetch(1).no_such_method
