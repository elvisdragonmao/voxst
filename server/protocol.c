#include "protocol.h"

#include <string.h>

uint16_t vox_read_u16(const uint8_t *data)
{
    return (uint16_t)((uint16_t)data[0] << 8 | data[1]);
}

uint32_t vox_read_u32(const uint8_t *data)
{
    return (uint32_t)vox_read_u16(data) << 16 | vox_read_u16(data + 2);
}

uint64_t vox_read_u64(const uint8_t *data)
{
    return (uint64_t)vox_read_u32(data) << 32 | vox_read_u32(data + 4);
}

static int16_t read_i16(const uint8_t *data)
{
    uint16_t value = vox_read_u16(data);
    return value <= INT16_MAX ? (int16_t)value : (int16_t)((int32_t)value - 65536);
}

void vox_write_u16(uint8_t *out, uint16_t value)
{
    out[0] = (uint8_t)(value >> 8);
    out[1] = (uint8_t)value;
}

void vox_write_u32(uint8_t *out, uint32_t value)
{
    vox_write_u16(out, (uint16_t)(value >> 16));
    vox_write_u16(out + 2, (uint16_t)value);
}

void vox_write_u64(uint8_t *out, uint64_t value)
{
    vox_write_u32(out, (uint32_t)(value >> 32));
    vox_write_u32(out + 4, (uint32_t)value);
}

bool vox_valid_angles(VoxAngles angles)
{
    return angles.yaw >= -18000 && angles.yaw < 18000 &&
           angles.pitch >= -8900 && angles.pitch <= 8900;
}

bool vox_decode_input(const uint8_t *data, size_t length, VoxInput *input)
{
    if (length != VOX_INPUT_SIZE || data[0] != VOX_VERSION || data[1] != 1)
        return false;

    memcpy(input->token, data + 2, VOX_TOKEN_SIZE);
    input->seq = vox_read_u32(data + 18);
    input->movement = data[22];
    input->angles = (VoxAngles){read_i16(data + 23), read_i16(data + 25)};
    return input->seq != 0 && (input->movement & 0xc0) == 0 && vox_valid_angles(input->angles);
}

bool vox_decode_edit(const uint8_t *data, size_t length, VoxEdit *edit)
{
    if (length != 16)
        return false;

    *edit = (VoxEdit){
        .id = vox_read_u32(data),
        .action = data[4],
        .x = read_i16(data + 5),
        .y = read_i16(data + 7),
        .z = read_i16(data + 9),
        .block = data[11],
        .angles = {read_i16(data + 12), read_i16(data + 14)},
    };
    return true;
}

static bool valid_text(const uint8_t *data, size_t length)
{
    for (size_t cursor = 0; cursor < length;) {
        uint32_t point = data[cursor++];
        size_t remaining = 0;
        uint32_t minimum = 0;
        if (point >= 0xf0 && point <= 0xf4) {
            point &= 0x07;
            remaining = 3;
            minimum = 0x10000;
        } else if (point >= 0xe0 && point <= 0xef) {
            point &= 0x0f;
            remaining = 2;
            minimum = 0x800;
        } else if (point >= 0xc2 && point <= 0xdf) {
            point &= 0x1f;
            remaining = 1;
            minimum = 0x80;
        } else if (point >= 0x80) {
            return false;
        }

        if (remaining > length - cursor)
            return false;
        for (size_t index = 0; index < remaining; index++) {
            uint8_t byte = data[cursor++];
            if ((byte & 0xc0) != 0x80)
                return false;
            point = (point << 6) | (byte & 0x3f);
        }

        if (point < minimum || point > 0x10ffff || (point >= 0xd800 && point <= 0xdfff) ||
            point < 0x20 || (point >= 0x7f && point <= 0x9f) || point == 0x2028 || point == 0x2029)
            return false;
    }
    return true;
}

bool vox_decode_string(const uint8_t *data, size_t length, size_t limit, uint16_t *size)
{
    if (length < 2)
        return false;

    uint16_t field_size = vox_read_u16(data);
    if (field_size == 0 || field_size > limit || field_size != length - 2 ||
        !valid_text(data + 2, field_size))
        return false;

    *size = field_size;
    return true;
}

size_t vox_encode_string(uint8_t *out, const uint8_t *data, uint16_t length)
{
    vox_write_u16(out, length);
    memcpy(out + 2, data, length);
    return (size_t)length + 2;
}
