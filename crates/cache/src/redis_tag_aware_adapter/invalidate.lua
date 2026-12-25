redis.replicate_commands()

local id = KEYS[1]
if '1' == ARGV[2] then
    local cursor = '0'
    repeat
        local result = redis.call('SSCAN', id, cursor, 'COUNT', 5000);
        cursor = result[1];
        local rems = {}

        for _, v in ipairs(result[2]) do
            local ok, _ = pcall(redis.call, 'DEL', ARGV[1]..v)
            if ok then
                table.insert(rems, v)
            end
        end
        if 0 < #rems then
            redis.call('SREM', id, unpack(rems))
        end
    until '0' == cursor;
end

redis.call('SUNIONSTORE', KEYS[2], id)
redis.call('DEL', id)

return redis.call('SSCAN', KEYS[2], '0', 'COUNT', 5000)
