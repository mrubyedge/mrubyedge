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

class Hash
  def deconstruct_keys(keys)
    self
  end

  alias to_hash to_h
  alias store []=
  alias include? has_key?
  alias member? has_key?
  alias key? has_key?
  alias value? has_value?

  def each_key
    each { |pair| yield pair[0] }
    self
  end

  def each_value
    each { |pair| yield pair[1] }
    self
  end

  def select
    result = {}
    each { |pair| result[pair[0]] = pair[1] if yield(pair) }
    result
  end

  def reject
    result = {}
    each { |pair| result[pair[0]] = pair[1] unless yield(pair) }
    result
  end
end
