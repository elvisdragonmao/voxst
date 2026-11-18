#ifndef VOXST_STORE_H
#define VOXST_STORE_H

#include "world.h"

typedef enum {
    VOX_STORE_ERROR = -1,
    VOX_STORE_NEW = 0,
    VOX_STORE_LOADED = 1,
} VoxStoreStatus;

int vox_store_lock(const char *path);
VoxStoreStatus vox_store_load(const char *path, VoxWorld *world);
bool vox_store_save(const char *path, const VoxWorld *world);

#endif
