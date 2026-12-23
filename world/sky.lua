-- name: Sky islands and a timber bridge
-- Islands narrow to stone-like tips beneath the grass.
local function island(cx, cy, cz, r)
    for x = -r, r do
        for z = -r, r do
            local d = math.sqrt(x*x + z*z)
            if d <= r then
                set(cx+x, cy, cz+z, 2)
                for y = 1, math.floor(r-d)+1 do
                    set(cx+x, cy-y, cz+z, 1)
                end
            end
        end
    end
end

island(0, 1, 6, 5)
island(0, 1, -9, 6)
island(-12, 5, -3, 4)
island(11, 8, -11, 5)
island(10, -1, 5, 3)
for z = -3, 1 do
    for x = -1, 1 do set(x, 1, z, 4) end
    if z % 2 == 1 then
        for _, x in ipairs({-1, 1}) do set(x, 2, z, 3) end
    end
end
-- A lookout with an open arch facing the bridge.
for y = 2, 6 do
    set(-2, y, -9, 3)
    set(2, y, -9, 3)
end
for x = -3, 3 do set(x, 7, -9, 4) end
