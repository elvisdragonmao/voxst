#ifndef VOXST_PROTOCOL_H
#define VOXST_PROTOCOL_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

enum {
    VOX_VERSION = 1,
    VOX_TICK_HZ = 20,
    VOX_PLAYER_LIMIT = 16,
    VOX_TOKEN_SIZE = 16,
    VOX_TCP_HEADER_SIZE = 5,
    VOX_INPUT_SIZE = 27,
    VOX_NAME_LIMIT = 24,
    VOX_CHAT_LIMIT = 256,
    VOX_ERROR_LIMIT = 128,
    VOX_CLIENT_PAYLOAD_MAX = 2 + VOX_CHAT_LIMIT,
    VOX_SEND_QUEUE_LIMIT = 512 * 1024,
};

enum VoxMessage {
    VOX_HELLO = 0x01,
    VOX_WELCOME = 0x02,
    VOX_WORLD_SNAPSHOT = 0x03,
    VOX_PLAYER_STATE = 0x04,
    VOX_EDIT_REQUEST = 0x06,
    VOX_EDIT_RESULT = 0x07,
    VOX_BLOCK_DELTA = 0x08,
    VOX_CHAT_SEND = 0x09,
    VOX_CHAT_BROADCAST = 0x0a,
    VOX_ERROR = 0x7f,
};

enum VoxError {
    VOX_ERROR_VERSION = 1,
    VOX_ERROR_FORMAT = 2,
    VOX_ERROR_PHASE = 3,
    VOX_ERROR_CAPACITY = 4,
    VOX_ERROR_BUSY = 5,
    VOX_ERROR_INTERNAL = 6,
};

enum VoxEditAction {
    VOX_PLACE = 1,
    VOX_BREAK = 2,
};

enum VoxEditResult {
    VOX_EDIT_OK = 0,
    VOX_EDIT_INVALID = 1,
    VOX_EDIT_NO_HIT = 2,
    VOX_EDIT_WRONG_TARGET = 3,
    VOX_EDIT_OCCUPIED = 4,
    VOX_EDIT_REVISION_EXHAUSTED = 5,
};

typedef struct {
    int16_t yaw, pitch;
} VoxAngles;

typedef struct {
    uint8_t token[VOX_TOKEN_SIZE];
    uint32_t seq;
    uint8_t movement;
    VoxAngles angles;
} VoxInput;

typedef struct {
    uint32_t id;
    uint8_t action;
    int16_t x, y, z;
    uint8_t block;
    VoxAngles angles;
} VoxEdit;

uint16_t vox_read_u16(const uint8_t *data);
uint32_t vox_read_u32(const uint8_t *data);
uint64_t vox_read_u64(const uint8_t *data);
void vox_write_u16(uint8_t *out, uint16_t value);
void vox_write_u32(uint8_t *out, uint32_t value);
void vox_write_u64(uint8_t *out, uint64_t value);

bool vox_valid_angles(VoxAngles angles);
bool vox_decode_input(const uint8_t *data, size_t length, VoxInput *input);
bool vox_decode_edit(const uint8_t *data, size_t length, VoxEdit *edit);
bool vox_decode_string(const uint8_t *data, size_t length, size_t limit, uint16_t *size);
size_t vox_encode_string(uint8_t *out, const uint8_t *data, uint16_t length);

#endif
