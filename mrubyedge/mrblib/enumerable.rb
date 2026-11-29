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
  def sum(initial = 0, &block)
    result = initial
    each { |*values| result += block ? yield(*values) : values.__svalue }
    result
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
end
