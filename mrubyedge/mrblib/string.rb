class String
  def each_byte
    bytes.each { |b| yield b }
    self
  end
end
