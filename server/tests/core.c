#include "protocol.h"
#include "world.h"

#include <assert.h>
#include <math.h>
#include <string.h>

static void test_protocol(void)
{
    uint8_t buffer[8];
    vox_write_u64(buffer, UINT64_C(0x01020304fabdeeff));
    assert(memcmp(buffer, (uint8_t[]){1, 2, 3, 4, 0xfa, 0xbd, 0xee, 0xff}, 8) == 0);
    assert(vox_read_u64(buffer) == UINT64_C(0x01020304fabdeeff));

    const uint8_t input_bytes[] = {
        1, 1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        0, 0, 0, 42, 1, 0x23, 0x28, 0xfb, 0x1e,
    };
    VoxInput input;
    assert(vox_decode_input(input_bytes, sizeof(input_bytes), &input));
    assert(input.seq == 42 && input.movement == 1 && input.angles.yaw == 9000);
    assert(input.angles.pitch == -1250 && input.token[15] == 15);
    assert(!vox_decode_input(input_bytes, sizeof(input_bytes) - 1, &input));

    const uint8_t edit_bytes[] = {0, 0, 0, 1, 2, 0xff, 0xff, 0, 3, 0, 1, 0, 0, 0, 0, 0};
    VoxEdit edit;
    assert(vox_decode_edit(edit_bytes, sizeof(edit_bytes), &edit));
    assert(edit.id == 1 && edit.action == VOX_BREAK && edit.x == -1 && edit.y == 3 && edit.z == 1);

    uint16_t length;
    const uint8_t greeting[] = {0, 6, 0xe4, 0xbd, 0xa0, 0xe5, 0xa5, 0xbd};
    assert(vox_decode_string(greeting, sizeof(greeting), VOX_CHAT_LIMIT, &length) && length == 6);
    assert(vox_encode_string(buffer, greeting + 2, length) == sizeof(greeting));
    assert(memcmp(greeting, buffer, sizeof(greeting)) == 0);
    assert(!vox_decode_string((uint8_t[]){0, 1, 0x1b}, 3, VOX_CHAT_LIMIT, &length));
    assert(!vox_decode_string((uint8_t[]){0, 2, 0xc0, 0xaf}, 4, VOX_CHAT_LIMIT, &length));
    assert(!vox_decode_string((uint8_t[]){0, 3, 0xed, 0xa0, 0x80}, 5, VOX_CHAT_LIMIT, &length));
    assert(!vox_decode_string(greeting, sizeof(greeting) - 1, VOX_CHAT_LIMIT, &length));
}

static void test_world(void)
{
    VoxWorld world;
    vox_world_generate(&world);
    assert(vox_world_get(&world, (VoxCell){0, 0, 0}) == VOX_GRASS);
    assert(vox_world_get(&world, (VoxCell){0, 3, 0}) == VOX_LOG);
    assert(vox_world_get(&world, (VoxCell){2, 1, -2}) == VOX_PLANKS);
    assert(vox_world_set(&world, (VoxCell){VOX_X_MIN, VOX_Y_MIN, VOX_Z_MIN}, VOX_DIRT));
    assert(world.blocks[0] == VOX_DIRT);
    assert(vox_world_set(&world, (VoxCell){VOX_X_MAX, VOX_Y_MAX, VOX_Z_MAX}, VOX_PLANKS));
    assert(world.blocks[VOX_WORLD_SIZE - 1] == VOX_PLANKS);
    assert(!vox_world_set(&world, (VoxCell){VOX_X_MAX + 1, VOX_Y_MAX, VOX_Z_MAX}, VOX_DIRT));

    VoxHit hit;
    VoxPosition spawn = {0, 3, 5};
    assert(vox_world_raycast(&world, spawn, (VoxAngles){0, 0}, &hit));
    assert(vox_same_cell(hit.block, (VoxCell){0, 3, 0}));
    assert(vox_same_cell(hit.normal, (VoxCell){0, 0, 1}));
    assert(!vox_world_raycast(&world, (VoxPosition){0, 3, 5.75}, (VoxAngles){0, 0}, &hit));
    assert(!vox_world_raycast(&world, spawn, (VoxAngles){0, 8900}, &hit));

    for (int tick = 0; tick < 20; tick++)
        vox_world_move(&world, &spawn, (VoxAngles){0, 0}, 1);
    assert(spawn.z == 0.5);
    vox_world_move(&world, &spawn, (VoxAngles){0, 0}, 8);
    vox_world_move(&world, &spawn, (VoxAngles){0, 0}, 1);
    assert(spawn.x == 0.5 && fabs(spawn.z) < 1e-12);
}

int main(void)
{
    test_protocol();
    test_world();
    return 0;
}
