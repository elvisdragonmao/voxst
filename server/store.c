#include "store.h"

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

enum {
    FILE_VERSION = 1,
    FILE_HEADER_SIZE = 14,
};

static char *add_suffix(const char *path, const char *suffix)
{
    size_t length = strlen(path);
    size_t suffix_length = strlen(suffix) + 1;
    if (length > SIZE_MAX - suffix_length) {
        errno = ENAMETOOLONG;
        return NULL;
    }

    char *name = malloc(length + suffix_length);
    if (name) {
        memcpy(name, path, length);
        memcpy(name + length, suffix, suffix_length);
    }
    return name;
}

int vox_store_lock(const char *path)
{
    char *lock_path = add_suffix(path, ".lock");
    if (!lock_path)
        return -1;

    int fd = open(lock_path, O_CREAT | O_RDWR | O_CLOEXEC, 0600);
    int failure = errno;
    free(lock_path);
    if (fd == -1) {
        errno = failure;
        return -1;
    }

    struct flock lock = {.l_type = F_WRLCK, .l_whence = SEEK_SET};
    if (fcntl(fd, F_SETLK, &lock) == -1) {
        failure = errno;
        close(fd);
        errno = failure;
        return -1;
    }
    return fd;
}

VoxStoreStatus vox_store_load(const char *path, VoxWorld *world)
{
    FILE *file = fopen(path, "rb");
    if (!file)
        return errno == ENOENT ? VOX_STORE_NEW : VOX_STORE_ERROR;

    uint8_t header[FILE_HEADER_SIZE];
    bool complete = fread(header, 1, sizeof(header), file) == sizeof(header) &&
                    fread(world->blocks, 1, sizeof(world->blocks), file) == sizeof(world->blocks) &&
                    fgetc(file) == EOF;
    bool io_error = ferror(file);
    if (fclose(file) == EOF || io_error) {
        errno = EIO;
        return VOX_STORE_ERROR;
    }

    if (!complete || memcmp(header, "VOXW", 4) != 0 || vox_read_u16(header + 4) != FILE_VERSION) {
        errno = EINVAL;
        return VOX_STORE_ERROR;
    }

    for (size_t i = 0; i < VOX_WORLD_SIZE; i++) {
        if (world->blocks[i] > VOX_PLANKS) {
            errno = EINVAL;
            return VOX_STORE_ERROR;
        }
    }
    world->revision = vox_read_u64(header + 6);
    return VOX_STORE_LOADED;
}

static bool write_all(int fd, const uint8_t *data, size_t length)
{
    while (length > 0) {
        ssize_t written = write(fd, data, length);
        if (written > 0) {
            data += written;
            length -= (size_t)written;
        } else if (written == 0) {
            errno = EIO;
            return false;
        } else if (errno != EINTR) {
            return false;
        }
    }
    return true;
}

bool vox_store_save(const char *path, const VoxWorld *world)
{
    char *temporary = add_suffix(path, ".tmp.XXXXXX");
    if (!temporary)
        return false;

    int fd = mkstemp(temporary);
    if (fd == -1) {
        int failure = errno;
        free(temporary);
        errno = failure;
        return false;
    }

    uint8_t header[FILE_HEADER_SIZE] = {'V', 'O', 'X', 'W'};
    vox_write_u16(header + 4, FILE_VERSION);
    vox_write_u64(header + 6, world->revision);
    bool saved = write_all(fd, header, sizeof(header)) &&
                 write_all(fd, world->blocks, sizeof(world->blocks)) &&
                 fsync(fd) == 0;
    int failure = errno;
    if (close(fd) == -1 && saved) {
        failure = errno;
        saved = false;
    }
    if (saved && rename(temporary, path) == -1) {
        failure = errno;
        saved = false;
    }
    if (!saved)
        unlink(temporary);

    free(temporary);
    if (!saved)
        errno = failure;
    return saved;
}
