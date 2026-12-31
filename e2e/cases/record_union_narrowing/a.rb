class Area
  def by_if(shape)
    if shape[:type] == :circle
      shape.no_such_method
    else
      shape.no_such_method
    end
    shape.no_such_method
    return unless shape[:type] == :square
    shape[:side].no_such_method
  end

  def by_alias(shape)
    shape.no_such_method if :circle == shape[:type]
    shape.no_such_method if shape[:type] == :triangle
  end

  def by_case(shape)
    case shape[:type]
    when :circle
      shape.no_such_method
    when :square
      shape.no_such_method
    else
      shape.no_such_method
    end
    case shape[:type]
    when :circle, :square
      shape.no_such_method
    when nil
      shape[:note].no_such_method
    end
  end

  def by_truthiness(shape)
    if shape[:type]
      shape.no_such_method
    else
      shape.no_such_method
    end
    shape.no_such_method if shape[:type].nil?
  end

  def by_optional(shape)
    if shape[:type]
      shape.no_such_method
    else
      shape.no_such_method
    end
  end

  def by_loose(shape)
    if shape[:type] == :circle
      shape.no_such_method
    else
      shape.no_such_method
    end
    shape.no_such_method if shape[:type].is_a?(String)
  end

  def by_assignment(shape)
    if (type = shape[:type]) == :circle
      shape.no_such_method
    end
    if shape[:type] == :circle && shape[:radius].no_such_method
      shape = { type: :square, side: 1 }
      shape[:type].no_such_method
    end
  end
end
