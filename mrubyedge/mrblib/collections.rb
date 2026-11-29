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

module Enumerable
  alias collect map
  alias entries to_a
  alias find_all select

  def all?(&block)
    each { |*values| return false unless block ? yield(*values) : values.__svalue }
    true
  end

  def any?(&block)
    each { |*values| return true if block ? yield(*values) : values.__svalue }
    false
  end

  def find(ifnone = nil)
    each { |*values| return values.__svalue if yield(*values) }
    ifnone.call if ifnone
  end
  alias detect find

  def grep(pattern, &block)
    result = []
    each do |*values|
      value = values.__svalue
      result << (block ? yield(*values) : value) if pattern === value
    end
    result
  end

  def include?(obj)
    each do |*values|
      value = values.__svalue
      return true if value.equal?(obj) || value == obj
    end
    false
  end
  alias member? include?

  def partition
    yes, no = [], []
    each { |*values| (yield(*values) ? yes : no) << values.__svalue }
    [yes, no]
  end

  def reject
    a = []
    each { |*values| a << values.__svalue unless yield(*values) }
    a
  end
  def count(*items, &block)
    raise ArgumentError, "too many arguments" if items.size > 1
    total = 0
    if items.empty?
      each { |*values| total += 1 if !block || yield(*values) }
    else
      item = items[0]
      each do |*values|
        value = values.__svalue
        total += 1 if value.equal?(item) || value == item
      end
    end
    total
  end

  def reduce(*args, &block)
    raise ArgumentError, "too many arguments" if args.size > 2
    operation = args.pop if args.last.kind_of?(Symbol)
    uninitialized = args.empty?
    result = args[0]
    each do |*values|
      value = values.__svalue
      if uninitialized
        result = value
        uninitialized = false
      elsif operation
        result = result.__send__(operation, value)
      else
        result = block.call(result, value)
      end
    end
    result
  end
  alias inject reduce

  def sum(initial = 0, &block)
    result = initial
    each { |*values| result += block ? yield(*values) : values.__svalue }
    result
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

class Range
  def to_a
    raise RangeError, "cannot convert endless range to an array" if self.end.nil?
    super
  end
end
