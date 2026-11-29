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
end
