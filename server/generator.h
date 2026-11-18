#ifndef VOXST_GENERATOR_H
#define VOXST_GENERATOR_H

#include "world.h"

bool vox_generate_lua(VoxWorld *world, const char *path, int64_t seed);

#endif
