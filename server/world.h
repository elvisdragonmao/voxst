#ifndef VOXST_WORLD_H
#define VOXST_WORLD_H

#include "protocol.h"

enum {
    VOX_X_MIN = -32, VOX_X_MAX = 31, VOX_WORLD_WIDTH = 64,
    VOX_Y_MIN = -8, VOX_Y_MAX = 23, VOX_WORLD_HEIGHT = 32,
    VOX_Z_MIN = -32, VOX_Z_MAX = 31, VOX_WORLD_DEPTH = 64,
    VOX_WORLD_SIZE = VOX_WORLD_WIDTH * VOX_WORLD_HEIGHT * VOX_WORLD_DEPTH,
    VOX_AIR = 0, VOX_DIRT = 1, VOX_GRASS = 2, VOX_LOG = 3, VOX_PLANKS = 4,
};

typedef struct {
    int x, y, z;
} VoxCell;

typedef struct {
    double x, y, z;
} VoxPosition;

typedef struct {
    uint64_t revision;
    uint8_t blocks[VOX_WORLD_SIZE];
} VoxWorld;

typedef struct {
    VoxCell block;
    VoxCell normal;
} VoxHit;

bool vox_world_contains(VoxCell cell);
bool vox_same_cell(VoxCell left, VoxCell right);
VoxCell vox_world_cell(VoxPosition position);
uint8_t vox_world_get(const VoxWorld *world, VoxCell cell);
bool vox_world_set(VoxWorld *world, VoxCell cell, uint8_t block);
void vox_world_generate(VoxWorld *world);
void vox_world_move(const VoxWorld *world, VoxPosition *position, VoxAngles angles, uint8_t movement);
bool vox_world_raycast(const VoxWorld *world, VoxPosition origin, VoxAngles angles, VoxHit *hit);

#endif
