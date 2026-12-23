#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <netinet/in.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>
#ifdef USE_LUA
#include <sys/stat.h>
#include <lua.h>
#include <lauxlib.h>
#include <lualib.h>
#endif

#define MIN_X (-32)
#define MIN_Y (-8)
#define MIN_Z (-32)
#define MAX_X 31
#define MAX_Y 23
#define MAX_Z 31
#define SX 64
#define SY 32
#define SZ 64
#define MAX_PLAYERS 64
#define PI 3.14159265358979323846

typedef struct {
    int fd, active, dead, move_mask, buf_len;
    unsigned int id, seq;
    char name[25], buf[1024];
    double x, y, z, yaw, pitch;
    unsigned long long last_udp;
} Player;

static volatile sig_atomic_t running = 1;
static unsigned char world[SX][SY][SZ];
static int block_count = 0;

static void on_sig(int s) { (void)s; running = 0; }

static unsigned long long now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (unsigned long long)ts.tv_sec * 1000ULL + (unsigned long long)(ts.tv_nsec / 1000000L);
}

static void sleep_ms(int ms) {
    struct timespec ts = {0, ms * 1000000L};
    nanosleep(&ts, NULL);
}

static int in_bounds(int x, int y, int z) {
    return x >= MIN_X && x <= MAX_X && y >= MIN_Y && y <= MAX_Y && z >= MIN_Z && z <= MAX_Z;
}

static void set_block(int x, int y, int z, int blk) {
    unsigned char *cell = &world[x - MIN_X][y - MIN_Y][z - MIN_Z];
    if (*cell == 0 && blk != 0) block_count++;
    if (*cell != 0 && blk == 0) block_count--;
    *cell = (unsigned char)blk;
}

#ifdef USE_LUA
static const char *DEFAULT_WORLD_LUA =
    "-- World generator\n"
    "for z = -16, 16 do\n"
    "    for x = -16, 16 do\n"
    "        set(x, 0, z, 2)\n"
    "    end\n"
    "end\n"
    "for y = 1, 5 do\n"
    "    set(0, y, 0, 3)\n"
    "end\n"
    "for i = -2, 2 do\n"
    "    set(i, 1, -2, 4)\n"
    "    set(i, 1, 2, 4)\n"
    "    set(-2, 1, i, 4)\n"
    "    set(2, 1, i, 4)\n"
    "end\n"
    "\n"
    "-- Changes (auto-appended by server)\n";

static void make_parent_dirs(const char *path) {
    char *copy = strdup(path);
    if (!copy) return;
    char *slash = strrchr(copy, '/');
    if (slash && slash != copy) {
        *slash = '\0';
        for (char *p = copy + 1; *p; p++)
            if (*p == '/') { *p = '\0'; mkdir(copy, 0775); *p = '/'; }
        mkdir(copy, 0775);
    }
    free(copy);
}

static int lua_set(lua_State *L) {
    int x = (int)luaL_checkinteger(L, 1), y = (int)luaL_checkinteger(L, 2);
    int z = (int)luaL_checkinteger(L, 3), b = (int)luaL_checkinteger(L, 4);
    if (in_bounds(x, y, z) && b >= 0 && b <= 4) set_block(x, y, z, b);
    return 0;
}
#endif

static FILE *load_world(const char *path) {
#ifdef USE_LUA
    make_parent_dirs(path);
    FILE *f = fopen(path, "r");
    if (!f) {
        f = fopen(path, "w");
        if (!f) { perror(path); return NULL; }
        fputs(DEFAULT_WORLD_LUA, f);
    }
    fclose(f);

    lua_State *L = luaL_newstate();
    if (!L) return NULL;
    luaL_openlibs(L);
    lua_register(L, "set", lua_set);
    if (luaL_dofile(L, path) != 0) {
        fprintf(stderr, "lua error: %s\n", lua_tostring(L, -1));
        lua_close(L);
        return NULL;
    }
    lua_close(L);

    FILE *save = fopen(path, "a");
    if (!save) perror(path);
    return save;
#else
    (void)path;
    for (int z = -16; z <= 16; z++)
        for (int x = -16; x <= 16; x++) set_block(x, 0, z, 2);
    for (int y = 1; y <= 5; y++) set_block(0, y, 0, 3);
    for (int i = -2; i <= 2; i++) {
        set_block(i, 1, -2, 4); set_block(i, 1, 2, 4);
        set_block(-2, 1, i, 4); set_block(2, 1, i, 4);
    }
    return NULL;
#endif
}

static int is_blocked(double x, double y, double z) {
    if (!isfinite(x) || !isfinite(y) || !isfinite(z)) return 1;
    int tx = (int)floor(x), ty = (int)floor(y), tz = (int)floor(z);
    if (!in_bounds(tx, ty, tz) || !in_bounds(tx, ty - 1, tz)) return 1;
    return world[tx - MIN_X][ty - MIN_Y][tz - MIN_Z] ||
           world[tx - MIN_X][ty - 1 - MIN_Y][tz - MIN_Z];
}

static void step_move(Player *p) {
    int fwd = (p->move_mask & 1) - ((p->move_mask >> 1) & 1);
    int right = ((p->move_mask >> 3) & 1) - ((p->move_mask >> 2) & 1);
    int up = ((p->move_mask >> 4) & 1) - ((p->move_mask >> 5) & 1);
    int m2 = fwd * fwd + right * right + up * up;
    if (!m2) return;

    double yaw = p->yaw * PI / 180.0, s = 0.20 / sqrt((double)m2);
    double dx = (-sin(yaw) * fwd + cos(yaw) * right) * s;
    double dy = up * s;
    double dz = (-cos(yaw) * fwd - sin(yaw) * right) * s;

    if (is_blocked(p->x, p->y, p->z)) { p->x += dx; p->y += dy; p->z += dz; return; }
    if (!is_blocked(p->x + dx, p->y, p->z)) p->x += dx;
    if (!is_blocked(p->x, p->y + dy, p->z)) p->y += dy;
    if (!is_blocked(p->x, p->y, p->z + dz)) p->z += dz;
}

static void send_str(Player *p, const char *s) {
    size_t len = strlen(s), sent = 0;
    for (int r = 0; !p->dead && p->fd >= 0 && sent < len; ) {
        ssize_t n = send(p->fd, s + sent, len - sent, 0);
        if (n > 0) { sent += (size_t)n; r = 0; }
        else if (n < 0 && errno == EINTR) continue;
        else if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK) && r++ < 200) sleep_ms(1);
        else p->dead = 1;
    }
}

static void broadcast(Player ps[], const char *s) {
    for (int i = 0; i < MAX_PLAYERS; i++)
        if (ps[i].active && !ps[i].dead) send_str(&ps[i], s);
}

static void handle_line(Player ps[], Player *p, const char *line, int slot,
                        int port, unsigned int *next_id, FILE *save) {
    char msg[1200];
    if (!p->active) {
        if (strncmp(line, "HELLO ", 6) != 0) {
            fprintf(stderr, "[WARN] invalid handshake: slot=%d line=%s\n", slot, line);
            p->dead = 1;
            return;
        }
        if (sscanf(line + 6, "%24s", p->name) != 1) strcpy(p->name, "Player");
        p->id = ++(*next_id);
        p->active = 1;
        printf("[INFO] join id=%u name=%s slot=%d\n", p->id, p->name, slot);

        snprintf(msg, sizeof(msg), "WELCOME %u %d\n", p->id, port);
        send_str(p, msg);
        for (int x = 0; x < SX; x++)
            for (int y = 0; y < SY; y++)
                for (int z = 0; z < SZ; z++)
                    if (world[x][y][z]) {
                        snprintf(msg, sizeof(msg), "SET %d %d %d %d\n",
                                 x + MIN_X, y + MIN_Y, z + MIN_Z, world[x][y][z]);
                        send_str(p, msg);
                    }
        for (int i = 0; i < MAX_PLAYERS; i++)
            if (i != slot && ps[i].active && !ps[i].dead) {
                snprintf(msg, sizeof(msg), "JOIN %u %s\n", ps[i].id, ps[i].name);
                send_str(p, msg);
            }
        snprintf(msg, sizeof(msg), "JOIN %u %s\n", p->id, p->name);
        broadcast(ps, msg);
    } else if (strncmp(line, "SET ", 4) == 0) {
        int x, y, z, b;
        if (sscanf(line + 4, "%d %d %d %d", &x, &y, &z, &b) == 4 &&
            in_bounds(x, y, z) && b >= 0 && b <= 4) {
            set_block(x, y, z, b);
            if (save) {
                if (fprintf(save, "set(%d, %d, %d, %d)\n", x, y, z, b) < 0)
                    fprintf(stderr, "[WARN] failed to write world save\n");
                fflush(save);
            }
            snprintf(msg, sizeof(msg), "SET %d %d %d %d\n", x, y, z, b);
            broadcast(ps, msg);
        }
    } else if (strncmp(line, "CHAT ", 5) == 0 && line[5]) {
        printf("[INFO] chat id=%u name=%s msg=%s\n", p->id, p->name, line + 5);
        snprintf(msg, sizeof(msg), "CHAT %s %s\n", p->name, line + 5);
        broadcast(ps, msg);
    }
}

int main(int argc, char **argv) {
    const char *listen_addr = "0.0.0.0", *world_path = "world.lua";
    int port = 46000, opt = 1;

    setvbuf(stdout, NULL, _IOLBF, 0);
    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "--listen") && i + 1 < argc) listen_addr = argv[++i];
        else if (!strcmp(argv[i], "--port") && i + 1 < argc) port = atoi(argv[++i]);
        else if (!strcmp(argv[i], "--world") && i + 1 < argc) world_path = argv[++i];
    }

    signal(SIGINT, on_sig);
    signal(SIGTERM, on_sig);
    signal(SIGPIPE, SIG_IGN);

    FILE *save = load_world(world_path);
#ifdef USE_LUA
    if (!save) return 1;
    printf("[INFO] world=%s (%d blocks)\n", world_path, block_count);
#else
    printf("[INFO] world=memory (%d blocks)\n", block_count);
#endif

    int tcp_fd = socket(AF_INET, SOCK_STREAM, 0);
    int udp_fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (tcp_fd < 0 || udp_fd < 0) { perror("socket"); return 1; }
    setsockopt(tcp_fd, SOL_SOCKET, SO_REUSEADDR, &opt, sizeof(opt));
    setsockopt(udp_fd, SOL_SOCKET, SO_REUSEADDR, &opt, sizeof(opt));

    struct sockaddr_in addr = {0};
    addr.sin_family = AF_INET;
    if (inet_pton(AF_INET, listen_addr, &addr.sin_addr) != 1) {
        fprintf(stderr, "invalid listen addr: %s\n", listen_addr);
        return 1;
    }

    addr.sin_port = htons((uint16_t)port);
    if (bind(tcp_fd, (struct sockaddr *)&addr, sizeof(addr)) || listen(tcp_fd, 32)) { perror("tcp"); return 1; }
    if (bind(udp_fd, (struct sockaddr *)&addr, sizeof(addr))) { perror("udp"); return 1; }

    fcntl(tcp_fd, F_SETFL, fcntl(tcp_fd, F_GETFL, 0) | O_NONBLOCK);
    fcntl(udp_fd, F_SETFL, fcntl(udp_fd, F_GETFL, 0) | O_NONBLOCK);
    printf("[INFO] listening %s TCP/UDP=%d\n", listen_addr, port);

    Player ps[MAX_PLAYERS];
    memset(ps, 0, sizeof(ps));
    for (int i = 0; i < MAX_PLAYERS; i++) ps[i].fd = -1;

    unsigned int next_id = 0;
    unsigned long long next_tick = now_ms() + 20;
    char udp_buf[256], msg[160];

    while (running) {
        for (int cfd; (cfd = accept(tcp_fd, NULL, NULL)) >= 0; ) {
            int slot = -1;
            for (int i = 0; i < MAX_PLAYERS; i++)
                if (ps[i].fd < 0) { slot = i; break; }
            if (slot < 0) { close(cfd); continue; }
            fcntl(cfd, F_SETFL, fcntl(cfd, F_GETFL, 0) | O_NONBLOCK);
            memset(&ps[slot], 0, sizeof(Player));
            ps[slot].fd = cfd;
            ps[slot].x = (double)slot; ps[slot].y = 3.0; ps[slot].z = 5.0;
            ps[slot].last_udp = now_ms() - 250;
        }

        for (ssize_t n; (n = recvfrom(udp_fd, udp_buf, sizeof(udp_buf) - 1, 0, NULL, NULL)) > 0; ) {
            udp_buf[n] = '\0';
            unsigned int id, seq;
            int mv;
            double yaw, pitch;
            if (sscanf(udp_buf, "INPUT %u %u %d %lf %lf", &id, &seq, &mv, &yaw, &pitch) == 5 &&
                mv >= 0 && mv <= 63 && isfinite(yaw) && isfinite(pitch)) {
                unsigned long long t = now_ms();
                for (int i = 0; i < MAX_PLAYERS; i++)
                    if (ps[i].active && !ps[i].dead && ps[i].id == id && seq > ps[i].seq) {
                        ps[i].seq = seq; ps[i].move_mask = mv;
                        ps[i].yaw = yaw; ps[i].pitch = pitch; ps[i].last_udp = t;
                        break;
                    }
            }
        }

        for (int i = 0; i < MAX_PLAYERS; i++) {
            Player *p = &ps[i];
            if (p->fd < 0 || p->dead) continue;
            while (!p->dead) {
                ssize_t n = recv(p->fd, p->buf + p->buf_len, sizeof(p->buf) - 1 - (size_t)p->buf_len, 0);
                if (n > 0) {
                    p->buf_len += (int)n;
                    p->buf[p->buf_len] = '\0';
                    char *nl;
                    while (!p->dead && (nl = memchr(p->buf, '\n', (size_t)p->buf_len))) {
                        char *e = nl;
                        while (e > p->buf && (e[-1] == '\r' || e[-1] == '\n')) e--;
                        *e = '\0';
                        handle_line(ps, p, p->buf, i, port, &next_id, save);
                        p->buf_len -= (int)(nl - p->buf + 1);
                        memmove(p->buf, nl + 1, (size_t)p->buf_len + 1);
                    }
                    if (p->buf_len >= (int)sizeof(p->buf) - 1) p->buf_len = 0;
                } else if (n == 0 || (errno != EINTR && errno != EAGAIN && errno != EWOULDBLOCK)) {
                    p->dead = 1;
                } else if (errno != EINTR) break;
            }
        }

        for (int i = 0; i < MAX_PLAYERS; i++) {
            if (ps[i].fd >= 0 && ps[i].dead) {
                close(ps[i].fd);
                ps[i].fd = -1;
                if (ps[i].active) {
                    printf("[INFO] leave id=%u name=%s slot=%d\n", ps[i].id, ps[i].name, i);
                    snprintf(msg, sizeof(msg), "LEAVE %u\n", ps[i].id);
                    broadcast(ps, msg);
                } else {
                    printf("[INFO] closed before join slot=%d\n", i);
                }
                ps[i].active = ps[i].dead = 0;
            }
        }

        unsigned long long t = now_ms();
        if (t >= next_tick) {
            for (int i = 0; i < MAX_PLAYERS; i++)
                if (ps[i].active && !ps[i].dead && t - ps[i].last_udp < 250) step_move(&ps[i]);
            for (int i = 0; i < MAX_PLAYERS; i++)
                if (ps[i].active && !ps[i].dead) {
                    snprintf(msg, sizeof(msg), "POS %u %.3f %.3f %.3f %.2f %.2f\n",
                             ps[i].id, ps[i].x, ps[i].y, ps[i].z, ps[i].yaw, ps[i].pitch);
                    broadcast(ps, msg);
                }
            next_tick = t + 20;
        }
        sleep_ms(2);
    }

    for (int i = 0; i < MAX_PLAYERS; i++) if (ps[i].fd >= 0) close(ps[i].fd);
    if (save) fclose(save);
    close(tcp_fd); close(udp_fd);
    return 0;
}
