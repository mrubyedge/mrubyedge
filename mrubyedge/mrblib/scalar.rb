module Comparable
  def <(other)
    n = self <=> other
    raise ArgumentError, "comparison failed" if n.nil?
    n < 0
  end

  def <=(other)
    n = self <=> other
    raise ArgumentError, "comparison failed" if n.nil?
    n <= 0
  end

  def >(other)
    n = self <=> other
    raise ArgumentError, "comparison failed" if n.nil?
    n > 0
  end

  def >=(other)
    n = self <=> other
    raise ArgumentError, "comparison failed" if n.nil?
    n >= 0
  end

  def ==(other)
    equal?(other) || (self <=> other) == 0
  end

  def between?(min, max)
    low = self <=> min
    raise ArgumentError, "comparison failed" if low.nil?
    return false if low < 0
    high = self <=> max
    raise ArgumentError, "comparison failed" if high.nil?
    high <= 0
  end
end

class Integer
  def upto(limit)
    i = self
    while i <= limit
      yield i
      break if i == limit
      i += 1
    end
    self
  end

  def downto(limit)
    i = self
    while i >= limit
      yield i
      break if i == limit
      i -= 1
    end
    self
  end
end

class String
  def each_byte
    bytes.each { |b| yield b }
    self
  end
end
