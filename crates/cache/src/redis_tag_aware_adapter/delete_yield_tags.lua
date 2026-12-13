local v = redis.call('GET', KEYS[1])
local e = redis.pcall('UNLINK', KEYS[1])

if type(e) ~= 'number' then
    redis.call('DEL', KEYS[1])
end

if not v or v:len() <= 13 or v:byte(1) ~= 0x9D or v:byte(6) ~= 0 or v:byte(10) ~= 0x5F then
    return ''
end

return v:sub(14, 13 + v:byte(13) + v:byte(12) * 256 + v:byte(11) * 65536)
