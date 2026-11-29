module Kernel
  def __pat_values(keys)
    raise TypeError, "deconstruct_keys must return Hash"
  end

  def __case_eqq(value)
    if kind_of?(Array)
      patterns = self
    elsif nil?
      return false
    elsif respond_to?(:to_a)
      patterns = to_a
      return self === value if patterns.nil?
      raise TypeError, "to_a must return Array" unless patterns.kind_of?(Array)
    else
      return !!(self === value)
    end

    limit = patterns.length
    i = 0
    while i < limit && i < patterns.length
      return true if patterns[i] === value
      i += 1
    end
    false
  end
end
