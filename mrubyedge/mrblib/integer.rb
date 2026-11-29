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
