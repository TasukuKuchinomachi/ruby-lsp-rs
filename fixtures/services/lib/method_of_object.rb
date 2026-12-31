class Copier
  def copy_object
    copied = Copied.new
    def copied.copy
      z = nil #: instance
      z.copy
    end
  end
end
