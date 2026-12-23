-- name: Volcano and spiral staircase
-- Terraced caldera with a southern pass and a spiral of stepping stones.
for x = -19, 19 do
    for z = -19, 19 do
        local r = math.sqrt(x*x + z*z)
        local h = math.max(0, 9 - math.floor(math.abs(r-12)*1.6))
        if z > 0 and math.abs(x) <= 2 then h = 0 end
        if r < 4 then h = -4 end
        set(x, h, z, h >= 7 and 1 or 2)
        for y = math.max(-4, h-3), h-1 do set(x, y, z, 1) end
    end
end
for i = 0, 27 do
    local a = i * math.pi/12
    local x, z = math.floor(4*math.cos(a)), math.floor(4*math.sin(a))
    local y = 1 + math.floor(i/2)
    set(x, y, z, 4)
    set(x+1, y, z, 4)
end
