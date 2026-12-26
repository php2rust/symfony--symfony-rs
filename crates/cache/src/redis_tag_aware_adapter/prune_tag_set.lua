if 'set' ~= redis.call('TYPE', KEYS[1]).ok then
    return 0
end

return redis.call('SSCAN', KEYS[1], ARGV[1], 'COUNT', 1000)
