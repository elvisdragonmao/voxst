#include "world.h"

#include <math.h>
#include <string.h>

bool vox_world_contains(VoxCell cell)
{
    return cell.x >= VOX_X_MIN && cell.x <= VOX_X_MAX &&
           cell.y >= VOX_Y_MIN && cell.y <= VOX_Y_MAX &&
           cell.z >= VOX_Z_MIN && cell.z <= VOX_Z_MAX;
}

bool vox_same_cell(VoxCell left, VoxCell right)
{
    return left.x == right.x && left.y == right.y && left.z == right.z;
}

VoxCell vox_world_cell(VoxPosition position)
{
    return (VoxCell){
        (int)floor(position.x + 0.5),
        (int)floor(position.y + 0.5),
        (int)floor(position.z + 0.5),
    };
}

static size_t index_of(VoxCell cell)
{
    return (size_t)(((cell.y - VOX_Y_MIN) * VOX_WORLD_DEPTH + cell.z - VOX_Z_MIN) *
                    VOX_WORLD_WIDTH + cell.x - VOX_X_MIN);
}

uint8_t vox_world_get(const VoxWorld *world, VoxCell cell)
{
    return vox_world_contains(cell) ? world->blocks[index_of(cell)] : VOX_AIR;
}

bool vox_world_set(VoxWorld *world, VoxCell cell, uint8_t block)
{
    if (!vox_world_contains(cell) || block > VOX_PLANKS)
        return false;
    world->blocks[index_of(cell)] = block;
    return true;
}

void vox_world_generate(VoxWorld *world)
{
    memset(world, 0, sizeof(*world));

    for (int z = -16; z <= 16; z++)
        for (int x = -16; x <= 16; x++)
            vox_world_set(world, (VoxCell){x, 0, z}, VOX_GRASS);

    for (int y = 1; y <= 5; y++)
        vox_world_set(world, (VoxCell){0, y, 0}, VOX_LOG);

    for (int edge = -2; edge <= 2; edge++) {
        vox_world_set(world, (VoxCell){edge, 1, -2}, VOX_PLANKS);
        vox_world_set(world, (VoxCell){edge, 1, 2}, VOX_PLANKS);
        vox_world_set(world, (VoxCell){-2, 1, edge}, VOX_PLANKS);
        vox_world_set(world, (VoxCell){2, 1, edge}, VOX_PLANKS);
    }
}

static double radians(int16_t centidegrees)
{
    return centidegrees * (3.14159265358979323846 / 18000.0);
}

static bool can_move(const VoxWorld *world, VoxPosition position)
{
    VoxCell cell = vox_world_cell(position);
    return vox_world_contains(cell) && vox_world_get(world, cell) == VOX_AIR;
}

void vox_world_move(const VoxWorld *world, VoxPosition *position, VoxAngles angles, uint8_t movement)
{
    int forward = (movement & 1) - ((movement >> 1) & 1);
    int right = ((movement >> 3) & 1) - ((movement >> 2) & 1);
    int up = ((movement >> 4) & 1) - ((movement >> 5) & 1);
    int magnitude_squared = forward * forward + right * right + up * up;
    if (magnitude_squared == 0)
        return;

    double yaw = radians(angles.yaw);
    /* 10 blocks per second at 20 Hz, split into two portions of 0.25 blocks. */
    double scale = 0.25 / sqrt(magnitude_squared);
    double dx = (-sin(yaw) * forward + cos(yaw) * right) * scale;
    double dy = up * scale;
    double dz = (-cos(yaw) * forward - sin(yaw) * right) * scale;

    for (int step = 0; step < 2; step++) {
        VoxPosition next = {position->x + dx, position->y, position->z};
        if (can_move(world, next))
            position->x = next.x;

        next = (VoxPosition){position->x, position->y + dy, position->z};
        if (can_move(world, next))
            position->y = next.y;

        next = (VoxPosition){position->x, position->y, position->z + dz};
        if (can_move(world, next))
            position->z = next.z;
    }
}

bool vox_world_raycast(const VoxWorld *world, VoxPosition origin, VoxAngles angles, VoxHit *hit)
{
    const double max_distance = 5.0;
    double yaw = radians(angles.yaw);
    double pitch = radians(angles.pitch);
    double start[] = {origin.x, origin.y, origin.z};
    double direction[] = {-sin(yaw) * cos(pitch), sin(pitch), -cos(yaw) * cos(pitch)};
    VoxCell cell = vox_world_cell(origin);
    int coordinates[] = {cell.x, cell.y, cell.z};
    int step[3];
    double next[3], increment[3];

    if (!vox_world_contains(cell) || vox_world_get(world, cell) != VOX_AIR)
        return false;

    for (int axis = 0; axis < 3; axis++) {
        if (fabs(direction[axis]) < 1e-12) {
            step[axis] = 0;
            next[axis] = INFINITY;
            increment[axis] = INFINITY;
        } else {
            step[axis] = direction[axis] > 0 ? 1 : -1;
            double boundary = coordinates[axis] + 0.5 * step[axis];
            next[axis] = (boundary - start[axis]) / direction[axis];
            increment[axis] = 1.0 / fabs(direction[axis]);
        }
    }

    for (;;) {
        double distance = fmin(next[0], fmin(next[1], next[2]));
        if (distance > max_distance)
            return false;

        int normal[3] = {0, 0, 0};
        bool found_face = false;
        /* Traverse simultaneous boundaries together. X, Y, Z break normal ties. */
        for (int axis = 0; axis < 3; axis++) {
            if (next[axis] - distance <= 1e-12) {
                coordinates[axis] += step[axis];
                next[axis] += increment[axis];
                if (!found_face) {
                    normal[axis] = -step[axis];
                    found_face = true;
                }
            }
        }

        cell = (VoxCell){coordinates[0], coordinates[1], coordinates[2]};
        if (!vox_world_contains(cell))
            return false;
        if (vox_world_get(world, cell) != VOX_AIR) {
            *hit = (VoxHit){cell, {normal[0], normal[1], normal[2]}};
            return true;
        }
    }
}
