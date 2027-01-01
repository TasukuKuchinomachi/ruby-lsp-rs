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

  def by_key_read_before(entry)
    entry[:size].no_such_method
    entry[:size].no_such_method if entry[:type] == :small
  end

  def by_key_narrowed_before(entry)
    return unless entry[:size].is_a?(Integer)
    entry[:size].no_such_method if entry[:type] == :large
  end

  def by_annotated_variable(shape)
    # @type var copy: shape
    copy = shape
    copy = 3 if copy[:type] == :circle
  end

  def by_fetch(shape)
    shape.no_such_method if shape.fetch(:type) == :circle
  end

  def by_string_key(document)
    document["radius"].no_such_method if document["type"] == :circle
  end

  def by_aliased_key(shape)
    shape.no_such_method if shape[:type] == :square
  end

  def by_partly_literal_key(shape)
    shape.no_such_method if shape[:type] == :square
  end

  def by_key_of_other_types(shape)
    shape.no_such_method if shape[:type] == :square
  end
end
