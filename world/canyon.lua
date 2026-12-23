-- name: Winding canyon and high crossings
-- A winding gorge with layered cliffs and two high crossings.
for z = -21, 21 do
    local mid = math.floor(3 * math.sin((z-5)*0.22))
    for x = -15, 15 do
        local d = math.abs(x-mid)
        local h = d < 4 and 0 or math.min(11, (d-3)*2 + math.floor(1.5*math.cos(z*0.4)))
        set(x, h, z, d < 4 and 1 or 2)
        for y = math.max(0, h-4), h-1 do
            set(x, y, z, y % 4 == 2 and 3 or 1)
        end
    end
    if z == -5 or z == 14 then
        for x = mid-8, mid+8 do
            for dz = -1, 1 do set(x, 10, z+dz, 4) end
            if math.abs(x-mid) == 4 then
                for y = 1, 9 do set(x, y, z, 3) end
            end
        end
    end
end
