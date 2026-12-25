redis.replicate_commands()

local id = KEYS[1]
local cursor = table.remove(ARGV)
redis.call('SREM', KEYS[2], unpack(ARGV))

return redis.call('SSCAN', KEYS[2], cursor, 'COUNT', 5000)
