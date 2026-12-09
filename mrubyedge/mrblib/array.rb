class Array
  def deconstruct
    self
  end

  alias collect! map!
  alias slice []
  alias initialize_copy replace

  def each_index
    i = 0
    while i < length
      yield(i)
      i += 1
    end
    self
  end

  def delete(value)
    pos = 0
    found = false
    while pos < length
      e = self[pos]
      if e.equal?(value) || e == value
        delete_at(pos)
        found = true
      else
        pos += 1
      end
    end
    return value if found
    yield(value) if block_given?
  end
end
