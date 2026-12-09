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
