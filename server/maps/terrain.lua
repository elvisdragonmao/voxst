function generate(seed)
    for z = -16, 16 do
        for x = -16, 16 do
            local height = math.floor(math.sin(x / 6 + seed / 10) + math.cos(z / 6))
            for y = -3, height - 1 do
                set_block(x, y, z, DIRT)
            end
            set_block(x, height, z, GRASS)
        end
    end
end
