#include "protocol.h"
#include "store.h"
#include "world.h"

#ifdef VOX_WITH_LUA
#include "generator.h"
#endif

#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

enum {
    DEFAULT_TCP_PORT = 46000,
    DEFAULT_UDP_PORT = 46001,
    CONNECTION_LIMIT = 2 * VOX_PLAYER_LIMIT,
    EDIT_QUEUE_LIMIT = 256,
    TICK_MS = 1000 / VOX_TICK_HZ,
    INPUT_TIMEOUT_MS = 250,
    HELLO_TIMEOUT_MS = 10000,
    ERROR_TIMEOUT_MS = 1000,
    READ_BUDGET = 16,
    DATAGRAM_BUDGET = 128,
    SAVE_INTERVAL_MS = 1000,
};

typedef enum {
    WAIT_HELLO,
    JOINING,
    ACTIVE,
    CLOSING,
    DEAD,
} Phase;

typedef struct {
    int fd;
    Phase phase;
    struct in_addr address;
    uint64_t deadline;
    uint8_t receive[VOX_TCP_HEADER_SIZE + VOX_CLIENT_PAYLOAD_MAX];
    size_t received, expected;
    uint8_t *send_queue;
    size_t send_start, send_end;
    uint32_t id;
    uint8_t token[VOX_TOKEN_SIZE];
    uint8_t name[VOX_NAME_LIMIT];
    uint16_t name_size;
    VoxPosition position;
    VoxAngles angles;
    VoxInput input;
    uint64_t input_time;
    uint32_t ack_seq, last_request;
} Connection;

typedef struct {
    Connection *connection;
    uint32_t player_id;
    VoxEdit request;
} PendingEdit;

typedef struct {
    int tcp, udp;
    uint16_t udp_port;
    uint32_t tick, next_player_id;
    Connection connections[CONNECTION_LIMIT];
    PendingEdit edits[EDIT_QUEUE_LIMIT];
    size_t edit_count;
    VoxWorld world;
    uint8_t world_snapshot[8 + VOX_WORLD_SIZE];
} Server;

typedef struct {
    struct in_addr bind_address;
    uint16_t tcp_port, udp_port;
    const char *world_path, *lua_path;
    int64_t seed;
} Options;

static volatile sig_atomic_t stopping;

static void stop(int signal_number)
{
    (void)signal_number;
    stopping = 1;
}

static uint64_t now_ms(void)
{
    struct timespec time;
    if (clock_gettime(CLOCK_MONOTONIC, &time) == -1) {
        perror("clock_gettime");
        exit(EXIT_FAILURE);
    }
    return (uint64_t)time.tv_sec * 1000 + (uint64_t)time.tv_nsec / 1000000;
}

static bool temporary_error(void)
{
    return errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR;
}

static void close_connection(Connection *connection)
{
    close(connection->fd);
    free(connection->send_queue);
    *connection = (Connection){.fd = -1};
}

static bool send_message(Connection *connection, uint8_t type, const uint8_t *payload, size_t size)
{
    if (connection->phase == DEAD || connection->phase == CLOSING)
        return false;

    size_t used = connection->send_end - connection->send_start;
    size_t frame_size = VOX_TCP_HEADER_SIZE + size;
    if (frame_size > VOX_SEND_QUEUE_LIMIT - used) {
        connection->phase = DEAD;
        return false;
    }

    if (!connection->send_queue) {
        connection->send_queue = malloc(VOX_SEND_QUEUE_LIMIT);
        if (!connection->send_queue) {
            connection->phase = DEAD;
            return false;
        }
    }

    if (frame_size > VOX_SEND_QUEUE_LIMIT - connection->send_end) {
        memmove(connection->send_queue, connection->send_queue + connection->send_start, used);
        connection->send_start = 0;
        connection->send_end = used;
    }

    uint8_t *out = connection->send_queue + connection->send_end;
    vox_write_u32(out, (uint32_t)size);
    out[4] = type;
    memcpy(out + VOX_TCP_HEADER_SIZE, payload, size);
    connection->send_end += frame_size;
    return true;
}

static void send_error(Connection *connection, uint16_t code, const char *message, uint64_t now)
{
    uint8_t payload[4 + VOX_ERROR_LIMIT];
    size_t size = strlen(message);
    if (size > VOX_ERROR_LIMIT)
        size = VOX_ERROR_LIMIT;
    vox_write_u16(payload, code);
    size_t length = vox_encode_string(payload + 2, (const uint8_t *)message, (uint16_t)size);
    if (send_message(connection, VOX_ERROR, payload, 2 + length)) {
        connection->phase = CLOSING;
        connection->deadline = now + ERROR_TIMEOUT_MS;
    }
}

static void flush_connection(Connection *connection)
{
    if (connection->send_start < connection->send_end) {
        ssize_t size = send(connection->fd, connection->send_queue + connection->send_start,
                            connection->send_end - connection->send_start, 0);
        if (size > 0)
            connection->send_start += (size_t)size;
        else if (size == 0 || !temporary_error())
            connection->phase = DEAD;
    }

    if (connection->send_start == connection->send_end) {
        connection->send_start = 0;
        connection->send_end = 0;
        if (connection->phase == CLOSING)
            connection->phase = DEAD;
    }
}

static void broadcast(Server *server, uint8_t type, const uint8_t *payload, size_t length)
{
    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        Connection *connection = &server->connections[i];
        if (connection->fd != -1 && connection->phase == ACTIVE)
            send_message(connection, type, payload, length);
    }
}

static void handle_chat(Server *server, Connection *connection, const uint8_t *data, size_t length,
                        uint64_t now)
{
    uint16_t size;
    if (!vox_decode_string(data, length, VOX_CHAT_LIMIT, &size)) {
        send_error(connection, VOX_ERROR_FORMAT, "Invalid chat text", now);
        return;
    }
    uint8_t payload[4 + 2 + VOX_NAME_LIMIT + 2 + VOX_CHAT_LIMIT];
    vox_write_u32(payload, connection->id);
    size_t offset = 4 + vox_encode_string(payload + 4, connection->name, connection->name_size);
    offset += vox_encode_string(payload + offset, data + 2, size);
    broadcast(server, VOX_CHAT_BROADCAST, payload, offset);
}

static void handle_frame(Server *server, Connection *connection, uint8_t type,
                         const uint8_t *data, size_t length, uint64_t now)
{
    if (type != VOX_HELLO && type != VOX_CHAT_SEND && type != VOX_EDIT_REQUEST) {
        send_error(connection, VOX_ERROR_FORMAT, "Unknown client message type", now);
        return;
    }
    if (connection->phase == WAIT_HELLO) {
        if (type != VOX_HELLO) {
            send_error(connection, VOX_ERROR_PHASE, "Expected HELLO", now);
        } else if (length < 2) {
            send_error(connection, VOX_ERROR_FORMAT, "Invalid HELLO", now);
        } else if (vox_read_u16(data) != VOX_VERSION) {
            send_error(connection, VOX_ERROR_VERSION, "Expected protocol version 1", now);
        } else if (!vox_decode_string(data + 2, length - 2, VOX_NAME_LIMIT, &connection->name_size)) {
            send_error(connection, VOX_ERROR_FORMAT, "Invalid player name", now);
        } else {
            memcpy(connection->name, data + 4, connection->name_size);
            connection->phase = JOINING;
        }
        return;
    }

    if (connection->phase != ACTIVE || type == VOX_HELLO) {
        send_error(connection, VOX_ERROR_PHASE, "Message not permitted in this phase", now);
    } else if (type == VOX_CHAT_SEND) {
        handle_chat(server, connection, data, length, now);
    } else {
        VoxEdit edit;
        if (!vox_decode_edit(data, length, &edit) || edit.id <= connection->last_request) {
            send_error(connection, VOX_ERROR_FORMAT, "Invalid edit request or request ID", now);
        } else if (server->edit_count == EDIT_QUEUE_LIMIT) {
            send_error(connection, VOX_ERROR_BUSY, "Edit queue is full", now);
        } else {
            connection->last_request = edit.id;
            server->edits[server->edit_count++] = (PendingEdit){connection, connection->id, edit};
        }
    }
}

static void read_connection(Server *server, Connection *connection, uint64_t now)
{
    for (int reads = 0; reads < READ_BUDGET; reads++) {
        ssize_t size = recv(connection->fd, connection->receive + connection->received,
                            connection->expected - connection->received, 0);
        if (size <= 0) {
            if (size == 0 || !temporary_error())
                connection->phase = DEAD;
            return;
        }
        connection->received += (size_t)size;
        if (connection->received != connection->expected)
            continue;

        if (connection->expected == VOX_TCP_HEADER_SIZE) {
            uint32_t length = vox_read_u32(connection->receive);
            if (length > VOX_CLIENT_PAYLOAD_MAX) {
                send_error(connection, VOX_ERROR_FORMAT, "Client payload too large", now);
                return;
            }
            if (length != 0) {
                connection->expected += length;
                continue;
            }
        }

        handle_frame(server, connection, connection->receive[4],
                     connection->receive + VOX_TCP_HEADER_SIZE,
                     connection->expected - VOX_TCP_HEADER_SIZE, now);
        connection->received = 0;
        connection->expected = VOX_TCP_HEADER_SIZE;
        if (connection->phase == DEAD || connection->phase == CLOSING)
            return;
    }
}

static Connection *find_token(Server *server, const uint8_t token[VOX_TOKEN_SIZE])
{
    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        Connection *connection = &server->connections[i];
        if (connection->fd != -1 && connection->phase == ACTIVE &&
            memcmp(connection->token, token, VOX_TOKEN_SIZE) == 0)
            return connection;
    }
    return NULL;
}

static void receive_udp(Server *server)
{
    for (int i = 0; i < DATAGRAM_BUDGET; i++) {
        uint8_t data[VOX_INPUT_SIZE + 1];
        struct sockaddr_in source = {0};
        socklen_t source_length = sizeof(source);
        ssize_t size = recvfrom(server->udp, data, sizeof(data), 0,
                                (struct sockaddr *)&source, &source_length);
        if (size < 0)
            return;

        VoxInput input;
        if (!vox_decode_input(data, (size_t)size, &input))
            continue;
        Connection *connection = find_token(server, input.token);
        if (!connection || source.sin_addr.s_addr != connection->address.s_addr ||
            input.seq <= connection->input.seq)
            continue;

        connection->input = input;
        connection->input_time = now_ms();
    }
}

static bool random_token(uint8_t token[VOX_TOKEN_SIZE])
{
    int fd = open("/dev/urandom", O_RDONLY | O_CLOEXEC);
    if (fd == -1)
        return false;

    size_t done = 0;
    while (done < VOX_TOKEN_SIZE) {
        ssize_t size = read(fd, token + done, VOX_TOKEN_SIZE - done);
        if (size > 0)
            done += (size_t)size;
        else if (size == 0 || errno != EINTR)
            break;
    }

    close(fd);
    return done == VOX_TOKEN_SIZE;
}

static bool player_in_cell(const Server *server, VoxCell cell)
{
    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        const Connection *connection = &server->connections[i];
        if (connection->fd != -1 && connection->phase == ACTIVE &&
            vox_same_cell(vox_world_cell(connection->position), cell))
            return true;
    }
    return false;
}

static bool spawn_in_cell(const Server *server, VoxPosition *position, VoxCell cell)
{
    if (vox_world_get(&server->world, cell) != VOX_AIR || player_in_cell(server, cell))
        return false;
    *position = (VoxPosition){cell.x, cell.y, cell.z};
    return true;
}

static bool find_spawn(const Server *server, VoxPosition *position)
{
    for (int x = 0; x < VOX_PLAYER_LIMIT; x++) {
        if (spawn_in_cell(server, position, (VoxCell){x, 3, 5}))
            return true;
    }

    for (int y = VOX_Y_MAX; y >= VOX_Y_MIN; y--)
        for (int z = VOX_Z_MIN; z <= VOX_Z_MAX; z++)
            for (int x = VOX_X_MIN; x <= VOX_X_MAX; x++)
                if (spawn_in_cell(server, position, (VoxCell){x, y, z}))
                    return true;
    return false;
}

static int compare_players(const void *left, const void *right)
{
    Connection *const *a = left;
    Connection *const *b = right;
    return ((*a)->id > (*b)->id) - ((*a)->id < (*b)->id);
}

static void send_players(Server *server, Connection *recipient)
{
    Connection *players[VOX_PLAYER_LIMIT];
    uint16_t count = 0;
    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        Connection *connection = &server->connections[i];
        if (connection->fd != -1 && connection->phase == ACTIVE)
            players[count++] = connection;
    }
    qsort(players, count, sizeof(players[0]), compare_players);

    const size_t player_size = 20;
    uint8_t data[10 + VOX_PLAYER_LIMIT * 20];
    vox_write_u32(data, server->tick);
    vox_write_u16(data + 8, count);
    for (size_t i = 0; i < count; i++) {
        const Connection *player = players[i];
        uint8_t *out = data + 10 + player_size * i;
        vox_write_u32(out, player->id);
        vox_write_u32(out + 4, (uint32_t)(int32_t)lround(player->position.x * 1000));
        vox_write_u32(out + 8, (uint32_t)(int32_t)lround(player->position.y * 1000));
        vox_write_u32(out + 12, (uint32_t)(int32_t)lround(player->position.z * 1000));
        vox_write_u16(out + 16, (uint16_t)player->angles.yaw);
        vox_write_u16(out + 18, (uint16_t)player->angles.pitch);
    }

    size_t length = 10 + player_size * count;
    for (size_t i = 0; i < count; i++) {
        if (!recipient || players[i] == recipient) {
            vox_write_u32(data + 4, players[i]->ack_seq);
            send_message(players[i], VOX_PLAYER_STATE, data, length);
        }
    }
}

static void finish_join(Server *server, Connection *connection, uint64_t now)
{
    unsigned player_count = 0;
    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        if (server->connections[i].fd != -1 && server->connections[i].phase == ACTIVE)
            player_count++;
    }
    if (player_count >= VOX_PLAYER_LIMIT || !find_spawn(server, &connection->position)) {
        send_error(connection, VOX_ERROR_CAPACITY, "No player slot or spawn available", now);
        return;
    }

    do {
        if (!random_token(connection->token)) {
            send_error(connection, VOX_ERROR_INTERNAL, "Cannot allocate session token", now);
            return;
        }
    } while (find_token(server, connection->token));

    if (server->next_player_id == UINT32_MAX) {
        send_error(connection, VOX_ERROR_INTERNAL, "Player IDs exhausted", now);
        return;
    }
    connection->id = ++server->next_player_id;
    uint8_t welcome[26];
    vox_write_u16(welcome, VOX_VERSION);
    vox_write_u32(welcome + 2, connection->id);
    memcpy(welcome + 6, connection->token, VOX_TOKEN_SIZE);
    vox_write_u16(welcome + 22, VOX_TICK_HZ);
    vox_write_u16(welcome + 24, server->udp_port);

    vox_write_u64(server->world_snapshot, server->world.revision);
    memcpy(server->world_snapshot + 8, server->world.blocks, VOX_WORLD_SIZE);
    if (send_message(connection, VOX_WELCOME, welcome, sizeof(welcome)) &&
        send_message(connection, VOX_WORLD_SNAPSHOT, server->world_snapshot, sizeof(server->world_snapshot))) {
        connection->phase = ACTIVE;
        send_players(server, connection);
    }
}

static uint8_t apply_edit(Server *server, const Connection *player, const VoxEdit *edit)
{
    VoxCell target = {edit->x, edit->y, edit->z};
    bool placing = edit->action == VOX_PLACE;
    bool valid_action = placing ? edit->block >= VOX_DIRT && edit->block <= VOX_PLANKS
                                : edit->action == VOX_BREAK && edit->block == VOX_AIR;
    if (!valid_action || !vox_valid_angles(edit->angles) || !vox_world_contains(target))
        return VOX_EDIT_INVALID;

    VoxHit hit;
    if (!vox_world_raycast(&server->world, player->position, edit->angles, &hit))
        return VOX_EDIT_NO_HIT;
    VoxCell expected = hit.block;
    if (placing) {
        expected.x += hit.normal.x;
        expected.y += hit.normal.y;
        expected.z += hit.normal.z;
    }
    if (!vox_same_cell(expected, target))
        return VOX_EDIT_WRONG_TARGET;
    if (placing && (vox_world_get(&server->world, target) != VOX_AIR || player_in_cell(server, target)))
        return VOX_EDIT_OCCUPIED;
    if (server->world.revision == UINT64_MAX)
        return VOX_EDIT_REVISION_EXHAUSTED;

    vox_world_set(&server->world, target, edit->block);
    uint8_t delta[15];
    vox_write_u64(delta, ++server->world.revision);
    vox_write_u16(delta + 8, (uint16_t)target.x);
    vox_write_u16(delta + 10, (uint16_t)target.y);
    vox_write_u16(delta + 12, (uint16_t)target.z);
    delta[14] = edit->block;
    broadcast(server, VOX_BLOCK_DELTA, delta, sizeof(delta));
    return VOX_EDIT_OK;
}

static void run_tick(Server *server, uint64_t now)
{
    server->tick++;
    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        Connection *connection = &server->connections[i];
        if (connection->fd == -1 || connection->phase != ACTIVE || connection->input.seq == 0)
            continue;
        connection->ack_seq = connection->input.seq;
        connection->angles = connection->input.angles;
        if (now - connection->input_time < INPUT_TIMEOUT_MS)
            vox_world_move(&server->world, &connection->position, connection->angles, connection->input.movement);
    }

    for (size_t i = 0; i < server->edit_count; i++) {
        PendingEdit *edit = &server->edits[i];
        Connection *connection = edit->connection;
        if (connection->fd == -1 || connection->id != edit->player_id || connection->phase != ACTIVE)
            continue;
        uint8_t result[13];
        vox_write_u32(result, edit->request.id);
        result[4] = apply_edit(server, connection, &edit->request);
        vox_write_u64(result + 5, server->world.revision);
        send_message(connection, VOX_EDIT_RESULT, result, sizeof(result));
    }
    server->edit_count = 0;

    if (server->tick % 2 == 0)
        send_players(server, NULL);
    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        Connection *connection = &server->connections[i];
        if (connection->fd != -1 && connection->phase == JOINING)
            finish_join(server, connection, now);
    }
}

static bool nonblocking(int fd)
{
    int flags = fcntl(fd, F_GETFL, 0);
    return flags != -1 && fcntl(fd, F_SETFL, flags | O_NONBLOCK) != -1;
}

static void accept_clients(Server *server, uint64_t now)
{
    for (int i = 0; i < READ_BUDGET; i++) {
        struct sockaddr_in address = {0};
        socklen_t length = sizeof(address);
        int fd = accept(server->tcp, (struct sockaddr *)&address, &length);
        if (fd == -1)
            return;

        Connection *available = NULL;
        for (size_t slot = 0; slot < CONNECTION_LIMIT; slot++) {
            if (server->connections[slot].fd == -1) {
                available = &server->connections[slot];
                break;
            }
        }
        if (!available || !nonblocking(fd)) {
            close(fd);
            continue;
        }
        *available = (Connection){
            .fd = fd,
            .phase = WAIT_HELLO,
            .address = address.sin_addr,
            .deadline = now + HELLO_TIMEOUT_MS,
            .expected = VOX_TCP_HEADER_SIZE,
        };
    }
}

static int open_socket(struct in_addr address, uint16_t *port, int type)
{
    int fd = socket(AF_INET, type, 0);
    if (fd == -1)
        return -1;
    struct sockaddr_in local = {
        .sin_family = AF_INET, .sin_addr = address, .sin_port = htons(*port),
    };
    socklen_t length = sizeof(local);
    int reuse = 1;
    if ((type == SOCK_STREAM && setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &reuse, sizeof(reuse)) == -1) ||
        !nonblocking(fd) || bind(fd, (struct sockaddr *)&local, length) == -1 ||
        (type == SOCK_STREAM && listen(fd, CONNECTION_LIMIT) == -1) ||
        getsockname(fd, (struct sockaddr *)&local, &length) == -1) {
        int failure = errno;
        close(fd);
        errno = failure;
        return -1;
    }
    *port = ntohs(local.sin_port);
    return fd;
}

static bool poll_connections(Server *server, uint64_t next_tick, uint64_t now)
{
    struct pollfd events[2 + CONNECTION_LIMIT] = {
        {server->tcp, POLLIN, 0}, {server->udp, POLLIN, 0},
    };

    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        Connection *connection = &server->connections[i];
        if (connection->fd != -1) {
            if (connection->phase == WAIT_HELLO && now >= connection->deadline)
                send_error(connection, VOX_ERROR_PHASE, "HELLO timed out", now);
            else if (connection->phase == CLOSING && now >= connection->deadline)
                connection->phase = DEAD;
            if (connection->phase == DEAD)
                close_connection(connection);
        }

        struct pollfd *event = &events[2 + i];
        event->fd = connection->fd;
        event->events = connection->phase == CLOSING ? 0 : POLLIN;
        if (connection->send_start < connection->send_end)
            event->events |= POLLOUT;
    }

    int timeout = next_tick > now ? (int)(next_tick - now) : 0;
    if (poll(events, 2 + CONNECTION_LIMIT, timeout) == -1) {
        if (errno == EINTR)
            return true;
        perror("poll");
        return false;
    }

    if ((events[0].revents | events[1].revents) & (POLLERR | POLLHUP | POLLNVAL)) {
        fputs("Listening socket failed\n", stderr);
        return false;
    }
    if (events[1].revents & POLLIN)
        receive_udp(server);

    now = now_ms();
    for (size_t i = 0; i < CONNECTION_LIMIT; i++) {
        short ready = events[2 + i].revents;
        Connection *connection = &server->connections[i];
        if (connection->phase == DEAD)
            continue;
        if (ready & (POLLERR | POLLNVAL)) {
            connection->phase = DEAD;
            continue;
        }
        if ((ready & POLLIN) && connection->phase != CLOSING)
            read_connection(server, connection, now);
        if ((ready & POLLOUT) && connection->phase != DEAD)
            flush_connection(connection);
        if (ready & POLLHUP)
            connection->phase = DEAD;
    }

    if (events[0].revents & POLLIN)
        accept_clients(server, now);
    return true;
}

static bool parse_port(const char *text, uint16_t *port)
{
    char *end;
    if (*text < '0' || *text > '9')
        return false;
    errno = 0;
    unsigned long value = strtoul(text, &end, 10);
    if (errno || *end || value > UINT16_MAX)
        return false;
    *port = (uint16_t)value;
    return true;
}

static bool parse_seed(const char *text, int64_t *seed)
{
    char *end;
    if (*text < '0' || *text > '9')
        return false;
    errno = 0;
    unsigned long long value = strtoull(text, &end, 10);
    if (errno || *end || value > INT64_MAX)
        return false;
    *seed = (int64_t)value;
    return true;
}

static bool generate_world(VoxWorld *world, const Options *options)
{
#ifdef VOX_WITH_LUA
    if (options->lua_path)
        return vox_generate_lua(world, options->lua_path, options->seed);
#else
    (void)options;
#endif
    vox_world_generate(world);
    return true;
}

static void usage(FILE *out, const char *exe)
{
    fprintf(out, "Usage: %s [--bind IPv4] [--tcp-port PORT] [--udp-port PORT] [--world PATH]\n", exe);
#ifdef VOX_WITH_LUA
    fputs("       [--lua SCRIPT [--seed INTEGER]]\n", out);
#endif
}

static bool parse_options(int argc, char **argv, Options *options)
{
    *options = (Options){
        .tcp_port = DEFAULT_TCP_PORT, .udp_port = DEFAULT_UDP_PORT,
    };

    inet_pton(AF_INET, "127.0.0.1", &options->bind_address);

    bool seed_given = false;
    for (int i = 1; i < argc; i += 2) {
        if (i + 1 == argc)
            return false;
        const char *option = argv[i], *value = argv[i + 1];
        bool valid = false;
        if (strcmp(option, "--bind") == 0)
            valid = inet_pton(AF_INET, value, &options->bind_address) == 1;
        else if (strcmp(option, "--tcp-port") == 0)
            valid = parse_port(value, &options->tcp_port);
        else if (strcmp(option, "--udp-port") == 0)
            valid = parse_port(value, &options->udp_port);
        else if (strcmp(option, "--world") == 0 && *value) {
            options->world_path = value;
            valid = true;
        } else if (strcmp(option, "--lua") == 0 && *value) {
            options->lua_path = value;
            valid = true;
        } else if (strcmp(option, "--seed") == 0) {
            valid = parse_seed(value, &options->seed);
            seed_given = true;
        }
        if (!valid)
            return false;
    }
    return !seed_given || options->lua_path;
}

int main(int argc, char **argv)
{
    if (argc == 2 && strcmp(argv[1], "--help") == 0) {
        usage(stdout, argv[0]);
        return EXIT_SUCCESS;
    }
    Options options;
    if (!parse_options(argc, argv, &options)) {
        usage(stderr, argv[0]);
        return EXIT_FAILURE;
    }

#ifndef VOX_WITH_LUA
    if (options.lua_path) {
        fputs("Lua support requires the voxst-server-lua build\n", stderr);
        return EXIT_FAILURE;
    }
#endif

    struct sigaction action = {.sa_handler = stop};
    sigemptyset(&action.sa_mask);
    if (sigaction(SIGINT, &action, NULL) == -1 || sigaction(SIGTERM, &action, NULL) == -1 ||
        signal(SIGPIPE, SIG_IGN) == SIG_ERR) {
        perror("signal handler");
        return EXIT_FAILURE;
    }

    Server *server = calloc(1, sizeof(*server));
    if (!server) {
        perror("server");
        return EXIT_FAILURE;
    }
    for (size_t i = 0; i < CONNECTION_LIMIT; i++)
        server->connections[i].fd = -1;
    int world_lock = -1;
    VoxStoreStatus store = VOX_STORE_NEW;
    if (options.world_path) {
        world_lock = vox_store_lock(options.world_path);
        if (world_lock == -1) {
            perror("Lock world");
            free(server);
            return EXIT_FAILURE;
        }

        store = vox_store_load(options.world_path, &server->world);
        if (store == VOX_STORE_ERROR) {
            perror("Load world");
            close(world_lock);
            free(server);
            return EXIT_FAILURE;
        }
    }
    if (store == VOX_STORE_NEW && !generate_world(&server->world, &options)) {
        if (world_lock != -1)
            close(world_lock);
        free(server);
        return EXIT_FAILURE;
    }

    server->tcp = open_socket(options.bind_address, &options.tcp_port, SOCK_STREAM);
    server->udp = open_socket(options.bind_address, &options.udp_port, SOCK_DGRAM);
    if (server->tcp == -1 || server->udp == -1) {
        fputs("Could not bind TCP or UDP listener; check address and ports\n", stderr);
        if (server->tcp != -1)
            close(server->tcp);
        if (server->udp != -1)
            close(server->udp);
        if (world_lock != -1)
            close(world_lock);
        free(server);
        return EXIT_FAILURE;
    }
    if (options.world_path && store == VOX_STORE_NEW && !vox_store_save(options.world_path, &server->world)) {
        perror("Create world");
        close(server->tcp);
        close(server->udp);
        close(world_lock);
        free(server);
        return EXIT_FAILURE;
    }
    server->udp_port = options.udp_port;
    printf("Voxst listening on %s TCP %u UDP %u\n", inet_ntoa(options.bind_address),
           (unsigned)options.tcp_port, (unsigned)options.udp_port);
    fflush(stdout);

    bool healthy = true;
    uint64_t next_tick = now_ms() + TICK_MS;
    uint64_t next_save = now_ms() + SAVE_INTERVAL_MS;
    uint64_t saved_revision = server->world.revision;
    while (!stopping && healthy) {
        uint64_t now = now_ms();
        if (now >= next_tick) {
            run_tick(server, now);
            next_tick += TICK_MS;
            /* A long pause should not trigger a burst of old simulation steps. */
            if (now >= next_tick + 4 * TICK_MS)
                next_tick = now + TICK_MS;
        }
        if (options.world_path && now >= next_save && saved_revision != server->world.revision) {
            if (vox_store_save(options.world_path, &server->world))
                saved_revision = server->world.revision;
            else
                perror("Save world");
            now = now_ms();
            next_save = now + SAVE_INTERVAL_MS;
        }
        healthy = poll_connections(server, next_tick, now);
    }

    if (world_lock != -1) {
        if (saved_revision != server->world.revision && !vox_store_save(options.world_path, &server->world)) {
            perror("Save world on shutdown");
            healthy = false;
        }
        close(world_lock);
    }

    for (size_t i = 0; i < CONNECTION_LIMIT; i++)
        if (server->connections[i].fd != -1)
            close_connection(&server->connections[i]);
    close(server->tcp);
    close(server->udp);
    free(server);
    return healthy ? EXIT_SUCCESS : EXIT_FAILURE;
}
