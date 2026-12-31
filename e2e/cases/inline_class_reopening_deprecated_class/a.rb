class Old
end

class Sub < Old
end

class UsesOld
  include OldMixin
end
