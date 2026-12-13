redis.replicate_commands()

local id = KEYS[1]
local cursor = table.remove(ARGV)
redis.call('SREM', '{'..id..'}'..id, unpack(ARGV))

return redis.call('SSCAN', '{'..id..'}'..id, cursor, 'COUNT', 5000)
