class Range
  def to_a
    raise RangeError, "cannot convert endless range to an array" if self.end.nil?
    super
  end
end
