#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <math.h>
#include <netdb.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#include <lua.h>
#include <lauxlib.h>
#include <lualib.h>

#define MIN_X (-32)
#define MIN_Y (-8)
#define MIN_Z (-32)
#define MAX_X 31
#define MAX_Y 23
#define MAX_Z 31
#define SX 64
#define SY 32
#define SZ 64
#define NUM_COLORS 9
#define TICK_MS 20
#define INPUT_TIMEOUT_MS 250
#define SEND_TIMEOUT_MS 2000
#define NAME_CHARS 24
#define NAME_SIZE 128
#define PI 3.14159265358979323846
#define HOME "world/saves/home.lua"
#define SAVES "world/saves"
#define CUSTOM "world/custom"

#ifdef __APPLE__
#define ASM_SECTION ".const_data\n"
#define ASM_NAME(name) "_" #name
#define ASM_END ".text\n"
#else
#define ASM_SECTION ".pushsection .rodata\n"
#define ASM_NAME(name) #name
#define ASM_END ".popsection\n"
#endif

#define EMBED(name, path)                                              \
    __asm__(ASM_SECTION                                                \
            ".globl " ASM_NAME(name) "\n" ASM_NAME(name) ":\n"         \
            ".incbin \"" path "\"\n.byte 0\n" ASM_END);                \
    extern const char name[]

EMBED(cabin_lua, "world/cabin.lua");
EMBED(sky_lua, "world/sky.lua");
EMBED(canyon_lua, "world/canyon.lua");
EMBED(crater_lua, "world/crater.lua");
EMBED(flat_lua, "world/flat.lua");

static const struct { const char *name, *script; } TERRAINS[] = {
    {"cabin", cabin_lua}, {"sky", sky_lua}, {"canyon", canyon_lua},
    {"crater", crater_lua}, {"flat", flat_lua},
};

typedef struct { const char *p; size_t len; } Str;

typedef struct { char *p; size_t len, cap; } Buf;

typedef struct {
    int fd, active, dead, move_mask, color;
    unsigned int id, seq;
    size_t slot;
    char name[NAME_SIZE];
    Buf in;
    double pos[3], yaw, pitch;
    unsigned long long last_udp;
} Player;

static volatile sig_atomic_t running = 1;
static unsigned char world[SX][SY][SZ];
static Player *players = NULL;
static size_t player_count = 0, player_cap = 0;

static const double BODY_MIN[3] = {0.2, -1.0, 0.2};
static const double BODY_MAX[3] = {0.8, 0.8, 0.8};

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

static void *grow(void *p, size_t size) {
    p = realloc(p, size);
    if (!p) { perror("realloc"); exit(1); }
    return p;
}

static void buf_add(Buf *b, const char *p, size_t len) {
    if (b->len + len + 1 > b->cap) {
        b->cap = (b->len + len + 1) * 2;
        b->p = grow(b->p, b->cap);
    }
    memcpy(b->p + b->len, p, len);
    b->len += len;
    b->p[b->len] = '\0';
}

static void buf_fmt(Buf *b, const char *fmt, ...) {
    char s[512];
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(s, sizeof(s), fmt, ap);
    va_end(ap);
    if (n > 0) buf_add(b, s, (size_t)n < sizeof(s) ? (size_t)n : sizeof(s) - 1);
}

static int utf8_next(const char *s, size_t len, unsigned int *out) {
    const unsigned char *p = (const unsigned char *)s;
    if (len == 0) return 0;
    int n = p[0] < 0x80 ? 1 : p[0] >= 0xC2 && p[0] < 0xE0 ? 2 :
            (p[0] & 0xF0) == 0xE0 ? 3 : p[0] >= 0xF0 && p[0] < 0xF5 ? 4 : 0;
    if (n == 0 || (size_t)n > len) return 0;
    unsigned int c = n == 1 ? p[0] : p[0] & (0x7Fu >> n);
    for (int i = 1; i < n; i++) {
        if ((p[i] & 0xC0) != 0x80) return 0;
        c = (c << 6) | (p[i] & 0x3Fu);
    }
    if ((n == 3 && c < 0x800) || (n == 4 && (c < 0x10000 || c > 0x10FFFF)) ||
        (c >= 0xD800 && c <= 0xDFFF)) return 0;
    *out = c;
    return n;
}

static int utf8_valid(const char *s, size_t len) {
    unsigned int c;
    for (int n; len > 0; s += n, len -= (size_t)n)
        if (!(n = utf8_next(s, len, &c))) return 0;
    return 1;
}

static int is_space(unsigned int c) {
    return (c >= 9 && c <= 13) || c == ' ' || c == 0x85 || c == 0xA0 || c == 0x1680 ||
           (c >= 0x2000 && c <= 0x200A) || c == 0x2028 || c == 0x2029 ||
           c == 0x202F || c == 0x205F || c == 0x3000;
}

static int is_control(unsigned int c) { return c < 0x20 || (c >= 0x7F && c < 0xA0); }

static Str next_token(Str *s) {
    unsigned int c;
    int n;
    while ((n = utf8_next(s->p, s->len, &c)) && is_space(c)) { s->p += n; s->len -= (size_t)n; }
    Str t = {s->p, 0};
    while ((n = utf8_next(s->p, s->len, &c)) && !is_space(c)) {
        s->p += n; s->len -= (size_t)n; t.len += (size_t)n;
    }
    return t;
}

static int strip_prefix(Str *s, const char *prefix) {
    size_t n = strlen(prefix);
    if (s->len < n || memcmp(s->p, prefix, n) != 0) return 0;
    s->p += n; s->len -= n;
    return 1;
}

static int parse_int(Str t, long long min, long long max, long long *out) {
    int neg = 0;
    long long v = 0;
    if (t.len > 0 && (*t.p == '+' || (*t.p == '-' && min < 0))) {
        neg = *t.p == '-';
        t.p++; t.len--;
    }
    if (t.len == 0) return 0;
    for (size_t i = 0; i < t.len; i++) {
        if (t.p[i] < '0' || t.p[i] > '9') return 0;
        v = v * 10 + (t.p[i] - '0');
        if (v > (1LL << 33)) return 0;
    }
    *out = neg ? -v : v;
    return *out >= min && *out <= max;
}

static int parse_double(Str t, double *out) {
    char s[256], *end;
    if (t.len == 0 || t.len >= sizeof(s)) return 0;
    memcpy(s, t.p, t.len);
    s[t.len] = '\0';
    if (strspn(s, "0123456789+-.eE") != t.len) return 0;
    *out = strtod(s, &end);
    return *end == '\0' && isfinite(*out);
}

static int in_bounds(int x, int y, int z) {
    return x >= MIN_X && x <= MAX_X && y >= MIN_Y && y <= MAX_Y && z >= MIN_Z && z <= MAX_Z;
}

static unsigned char *cell_at(int x, int y, int z) {
    return &world[x - MIN_X][y - MIN_Y][z - MIN_Z];
}

static void set_block(int x, int y, int z, int blk) {
    unsigned char *cell = cell_at(x, y, z);
    if (blk == 0 || *cell == 0) *cell = (unsigned char)blk;
}

static void make_dirs(const char *path) {
    char *copy = strdup(path);
    if (!copy) return;
    for (char *p = copy + 1; *p; p++)
        if (*p == '/') { *p = '\0'; mkdir(copy, 0777); *p = '/'; }
    free(copy);
}

static char *read_file(const char *path, size_t *len) {
    FILE *f = fopen(path, "rb");
    if (!f) { perror(path); return NULL; }
    Buf b = {0};
    char tmp[4096];
    buf_add(&b, "", 0);
    for (size_t n; (n = fread(tmp, 1, sizeof(tmp), f)) > 0; ) buf_add(&b, tmp, n);
    int bad = ferror(f);
    fclose(f);
    if (bad || !utf8_valid(b.p, b.len)) {
        fprintf(stderr, "Cannot read %s as UTF-8\n", path);
        free(b.p);
        return NULL;
    }
    *len = b.len;
    return b.p;
}

static int write_new(const char *path, const char *script, size_t len, int newline) {
    int fd = open(path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0666);
    if (fd < 0) { perror(path); return 0; }
    FILE *f = fdopen(fd, "w");
    if (!f) { perror(path); close(fd); unlink(path); return 0; }
    int ok = fwrite(script, 1, len, f) == len;
    if (ok && newline && (len == 0 || script[len - 1] != '\n')) ok = fputc('\n', f) != EOF;
    if (fclose(f) != 0) ok = 0;
    if (!ok) { perror(path); unlink(path); }
    return ok;
}

static char *create_save(const char *name, const char *script, size_t len) {
    static const char *allowed =
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_ ";
    size_t n = strlen(name);
    if (n == 0 || n > 32 || strspn(name, allowed) != n || name[0] == ' ' || name[n - 1] == ' ') {
        fprintf(stderr, "Use 1-32 letters, numbers, spaces, - or _\n");
        return NULL;
    }
    char path[128];
    snprintf(path, sizeof(path), SAVES "/%s.lua", name);
    make_dirs(path);
    return write_new(path, script, len, 1) ? strdup(path) : NULL;
}

static char *prepare_custom(const char *real) {
    char *stem = strdup(strrchr(real, '/') + 1);
    if (!stem) return NULL;
    char *dot = strrchr(stem, '.');
    if (dot && dot != stem) *dot = '\0';
    Buf save = {0};
    buf_add(&save, SAVES "/", strlen(SAVES "/"));
    buf_add(&save, stem, strlen(stem));
    buf_add(&save, ".lua", 4);
    if (access(save.p, F_OK) != 0) {
        size_t len;
        char *script = read_file(real, &len);
        free(save.p);
        save.p = script ? create_save(stem, script, len) : NULL;
        free(script);
    }
    free(stem);
    return save.p;
}

static char *prepare_world(const char *path) {
    if (strcmp(path, "world.lua") == 0) path = HOME;
    if (access(path, F_OK) != 0) {
        if (strcmp(path, HOME) == 0) return create_save("home", cabin_lua, strlen(cabin_lua));
        return strdup(path);
    }

    char real[PATH_MAX], other[PATH_MAX], name[64];
    if (!realpath(path, real)) { perror(path); return NULL; }
    if (realpath(CUSTOM, other)) {
        size_t n = strlen(other);
        if (strncmp(real, other, n) == 0 && real[n] == '/' && !strchr(real + n + 1, '/'))
            return prepare_custom(real);
    }
    for (size_t i = 0; i < sizeof(TERRAINS) / sizeof(*TERRAINS); i++) {
        snprintf(name, sizeof(name), "world/%s.lua", TERRAINS[i].name);
        if (!realpath(name, other) || strcmp(real, other) != 0) continue;
        snprintf(name, sizeof(name), SAVES "/%s.lua", TERRAINS[i].name);
        if (access(name, F_OK) == 0) return strdup(name);
        return create_save(TERRAINS[i].name, TERRAINS[i].script, strlen(TERRAINS[i].script));
    }
    return strdup(path);
}

static int lua_set(lua_State *L) {
    int v[4];
    for (int i = 0; i < 4; i++) {
        lua_Integer n = luaL_checkinteger(L, i + 1);
        if (i < 3 ? n < INT_MIN || n > INT_MAX : n < 0) return luaL_argerror(L, i + 1, "out of range");
        v[i] = n > INT_MAX ? INT_MAX : (int)n;
    }
    if (in_bounds(v[0], v[1], v[2]) && v[3] <= 4) set_block(v[0], v[1], v[2], v[3]);
    return 0;
}

static int run_script(const char *path, const char *script, size_t len) {
    lua_State *L = luaL_newstate();
    if (!L) return 0;
    luaL_openlibs(L);
    int ok = luaL_dostring(L, "debug, package.loaded.debug, package.loadlib = nil\n"
                              "package.searchers[4], package.searchers[3] = nil") == LUA_OK;
    lua_register(L, "set", lua_set);
    ok = ok && luaL_loadbufferx(L, script, len, path, "t") == LUA_OK &&
         lua_pcall(L, 0, 0, 0) == LUA_OK;
    if (!ok) fprintf(stderr, "lua error: %s\n", lua_tostring(L, -1));
    lua_close(L);
    return ok;
}

static FILE *load_world(const char *path) {
    make_dirs(path);
    if (access(path, F_OK) != 0 && !write_new(path, flat_lua, strlen(flat_lua), 0)) return NULL;

    int fd = open(path, O_WRONLY | O_APPEND | O_CLOEXEC);
    FILE *save = fd < 0 ? NULL : fdopen(fd, "a");
    if (!save) { perror(path); return NULL; }
    if (flock(fd, LOCK_EX | LOCK_NB) != 0) {
        fprintf(stderr, "Cannot lock %s: %s\n", path, strerror(errno));
        fclose(save);
        return NULL;
    }

    size_t len;
    char *script = read_file(path, &len);
    int ok = script && run_script(path, script, len);
    free(script);
    if (!ok) { fclose(save); return NULL; }
    return save;
}

static void occupied(const double pos[3], int lo[3], int hi[3]) {
    for (int i = 0; i < 3; i++) {
        lo[i] = (int)floor(pos[i] + BODY_MIN[i] + 1e-9);
        hi[i] = (int)floor(pos[i] + BODY_MAX[i] - 1e-9);
    }
}

static int is_blocked(const double pos[3]) {
    int lo[3], hi[3];
    occupied(pos, lo, hi);
    for (int x = lo[0]; x <= hi[0]; x++)
        for (int y = lo[1]; y <= hi[1]; y++)
            for (int z = lo[2]; z <= hi[2]; z++)
                if (!in_bounds(x, y, z) || *cell_at(x, y, z)) return 1;
    return 0;
}

static int try_spawn(double pos[3], int x, int y, int z) {
    pos[0] = x; pos[1] = y; pos[2] = z;
    if (is_blocked(pos)) return 0;
    for (size_t i = 0; i < player_count; i++) {
        const double *other = players[i].pos;
        if (fabs(other[0] - pos[0]) < 1.0 && fabs(other[1] - pos[1]) < 2.0 &&
            fabs(other[2] - pos[2]) < 1.0) return 0;
    }
    return 1;
}

static int spawn_position(double pos[3]) {
    for (int x = 0; x < 16; x++)
        if (try_spawn(pos, x, 3, 5)) return 1;
    for (int i = 0; i < MAX_Y - MIN_Y; i++) {
        int y = i <= MAX_Y - 3 ? 3 + i : MAX_Y - i;
        for (int z = MIN_Z; z <= MAX_Z; z++)
            for (int x = MIN_X; x <= MAX_X; x++)
                if (try_spawn(pos, x, y, z)) return 1;
    }
    return 0;
}

static void slide_into_gap(Player *p, int axis, double step, int vertical) {
    int side_axis = 2 - axis, rise = vertical ? 5 : 0, best = INT_MAX, side = 0, up = 0;
    for (int u = -rise; u <= rise; u++)
        for (int s = -5; s <= 5; s++) {
            double gap[3] = {p->pos[0], p->pos[1], p->pos[2]};
            if (abs(s) + abs(u) >= best) continue;
            gap[1] += u * 0.1;
            gap[side_axis] += s * 0.1;
            if (is_blocked(gap)) continue;
            gap[axis] += step;
            if (is_blocked(gap)) continue;
            best = abs(s) + abs(u); side = s; up = u;
        }
    if (best == INT_MAX) return;
    double next[3] = {p->pos[0], p->pos[1], p->pos[2]};
    next[1] += ((up > 0) - (up < 0)) * 0.1;
    next[side_axis] += ((side > 0) - (side < 0)) * 0.1;
    if (!is_blocked(next)) memcpy(p->pos, next, sizeof(next));
}

static void step_move(Player *p) {
    int fwd = (p->move_mask & 1) - ((p->move_mask >> 1) & 1);
    int right = ((p->move_mask >> 3) & 1) - ((p->move_mask >> 2) & 1);
    int up = ((p->move_mask >> 4) & 1) - ((p->move_mask >> 5) & 1);
    int m2 = fwd * fwd + right * right + up * up;
    if (!m2) return;

    double yaw = p->yaw * (PI / 180.0), s = 0.20 / sqrt((double)m2);
    double diff[3] = {
        (-sin(yaw) * fwd + cos(yaw) * right) * s,
        up * s,
        (-cos(yaw) * fwd - sin(yaw) * right) * s,
    };
    int main_axis = fabs(diff[0]) > fabs(diff[2]) ? 0 : 2;

    for (int axis = 0; axis < 3; axis++) {
        double temp[3] = {p->pos[0], p->pos[1], p->pos[2]};
        temp[axis] += diff[axis];
        int blocked = is_blocked(temp);
        if (blocked)
            temp[axis] = diff[axis] > 0.0 ? floor(temp[axis] + BODY_MAX[axis]) - BODY_MAX[axis]
                                          : ceil(temp[axis] + BODY_MIN[axis]) - BODY_MIN[axis];
        if (!is_blocked(temp)) p->pos[axis] = temp[axis];
        if (blocked && axis == main_axis) slide_into_gap(p, axis, diff[axis], up == 0);
    }
}

static void send_buf(Player *p, const char *s, size_t len) {
    while (!p->dead && len > 0) {
        ssize_t n = send(p->fd, s, len, 0);
        if (n > 0) { s += n; len -= (size_t)n; }
        else if (n < 0 && errno == EINTR) continue;
        else if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) {
            struct pollfd pfd = {p->fd, POLLOUT, 0};
            int ready = poll(&pfd, 1, SEND_TIMEOUT_MS);
            if (ready == 0 || (ready < 0 && errno != EINTR)) p->dead = 1;
        } else p->dead = 1;
    }
}

static void broadcast(const char *s, size_t len) {
    for (size_t i = 0; i < player_count; i++)
        if (players[i].active) send_buf(&players[i], s, len);
}

static void broadcast_fmt(const char *fmt, ...) {
    char msg[512];
    va_list ap;
    va_start(ap, fmt);
    int n = vsnprintf(msg, sizeof(msg), fmt, ap);
    va_end(ap);
    broadcast(msg, (size_t)n);
}

static void wire_name(const char *name, char *out) {
    for (; *name; name++) {
        if (*name == '%' || *name == ' ') {
            memcpy(out, *name == '%' ? "%25" : "%20", 3);
            out += 3;
        } else *out++ = *name;
    }
    *out = '\0';
}

static int name_taken(const Player *p, const char *name) {
    for (size_t i = 0; i < player_count; i++)
        if (&players[i] != p && players[i].active && !players[i].dead &&
            strcmp(players[i].name, name) == 0) return 1;
    return 0;
}

static int allocate_color(const Player *p, int request) {
    size_t counts[NUM_COLORS] = {0};
    if (request != 0) return request;
    for (size_t i = 0; i < player_count; i++)
        if (&players[i] != p && players[i].active && !players[i].dead) counts[players[i].color]++;
    int best = 1;
    for (int i = 2; i < NUM_COLORS; i++)
        if (counts[i] < counts[best]) best = i;
    return best;
}

static void set_profile(Player *p, Str fields) {
    char base[NAME_CHARS * 4 + 1];
    size_t len = 0;
    long long color;
    unsigned int c;
    Str name = next_token(&fields);
    for (int n, count = 0; count < NAME_CHARS && (n = utf8_next(name.p, name.len, &c)); ) {
        if (!is_control(c)) { memcpy(base + len, name.p, (size_t)n); len += (size_t)n; count++; }
        name.p += n; name.len -= (size_t)n;
    }
    base[len] = '\0';
    if (len == 0) strcpy(base, "Player");
    if (!parse_int(next_token(&fields), 0, NUM_COLORS - 1, &color)) color = 0;

    p->color = allocate_color(p, (int)color);
    snprintf(p->name, sizeof(p->name), "%s", base);
    for (unsigned int n = 2; name_taken(p, p->name); n++)
        snprintf(p->name, sizeof(p->name), "%s %u", base, n);
}

static void send_welcome(Player *p, int port) {
    char name[NAME_SIZE * 3];
    Buf b = {0};
    buf_fmt(&b, "WELCOME %u %d\n", p->id, port);
    for (int x = MIN_X; x <= MAX_X; x++)
        for (int y = MIN_Y; y <= MAX_Y; y++)
            for (int z = MIN_Z; z <= MAX_Z; z++)
                if (*cell_at(x, y, z)) buf_fmt(&b, "SET %d %d %d %d\n", x, y, z, *cell_at(x, y, z));
    for (size_t i = 0; i < player_count; i++) {
        Player *other = &players[i];
        if (other == p || !other->active || other->dead) continue;
        wire_name(other->name, name);
        buf_fmt(&b, "JOIN %u %s %d\n", other->id, name, other->color);
    }
    send_buf(p, b.p, b.len);
    free(b.p);
}

static void handle_set(Str rest, FILE *save) {
    long long v[4];
    for (int i = 0; i < 4; i++)
        if (!parse_int(next_token(&rest), i < 3 ? INT_MIN : 0, INT_MAX, &v[i])) return;
    int x = (int)v[0], y = (int)v[1], z = (int)v[2], b = (int)v[3];
    if (!in_bounds(x, y, z) || b > 4 || (*cell_at(x, y, z) != 0) != (b == 0)) return;
    for (size_t i = 0; b != 0 && i < player_count; i++) {
        int lo[3], hi[3];
        occupied(players[i].pos, lo, hi);
        if (!players[i].dead && x >= lo[0] && x <= hi[0] && y >= lo[1] && y <= hi[1] &&
            z >= lo[2] && z <= hi[2]) return;
    }
    if (fprintf(save, "set(%d, %d, %d, %d)\n", x, y, z, b) < 0 || fflush(save) != 0) {
        fprintf(stderr, "[WARN] failed to append world save: %s\n", strerror(errno));
        clearerr(save);
        return;
    }
    set_block(x, y, z, b);
    broadcast_fmt("SET %d %d %d %d\n", x, y, z, b);
}

static void handle_line(Player *p, Str line, int port, unsigned int *next_id, FILE *save) {
    char name[NAME_SIZE * 3];
    if (!utf8_valid(line.p, line.len)) { p->dead = 1; return; }
    while (line.len > 0 && (line.p[line.len - 1] == '\r' || line.p[line.len - 1] == '\n')) line.len--;

    if (strip_prefix(&line, p->active ? "PROFILE " : "HELLO ")) {
        int joining = !p->active;
        set_profile(p, line);
        if (joining) {
            p->id = ++(*next_id);
            p->active = 1;
            fprintf(stderr, "[INFO] player joined: id=%u name=%s slot=%zu\n", p->id, p->name, p->slot);
            send_welcome(p, port);
        }
        wire_name(p->name, name);
        broadcast_fmt("JOIN %u %s %d\n", p->id, name, p->color);
    } else if (!p->active) {
        p->dead = 1;
    } else if (strip_prefix(&line, "SET ")) {
        handle_set(line, save);
    } else if (strip_prefix(&line, "CHAT ") && line.len > 0) {
        Buf b = {0};
        fprintf(stderr, "[INFO] chat: id=%u name=%s msg=%.*s\n", p->id, p->name, (int)line.len, line.p);
        wire_name(p->name, name);
        buf_fmt(&b, "CHAT %s ", name);
        buf_add(&b, line.p, line.len);
        buf_add(&b, "\n", 1);
        broadcast(b.p, b.len);
        free(b.p);
    }
}

static void read_player(Player *p, int port, unsigned int *next_id, FILE *save) {
    char tmp[4096];
    while (!p->dead) {
        ssize_t n = recv(p->fd, tmp, sizeof(tmp), 0);
        if (n > 0) {
            size_t start = 0, scan = p->in.len;
            buf_add(&p->in, tmp, (size_t)n);
            for (char *nl; !p->dead && (nl = memchr(p->in.p + scan, '\n', p->in.len - scan)); ) {
                size_t end = (size_t)(nl - p->in.p) + 1;
                handle_line(p, (Str){p->in.p + start, end - start}, port, next_id, save);
                start = scan = end;
            }
            p->in.len -= start;
            memmove(p->in.p, p->in.p + start, p->in.len);
        } else if (n == 0) {
            if (p->in.len > 0) handle_line(p, (Str){p->in.p, p->in.len}, port, next_id, save);
            p->dead = 1;
        } else if (errno == EAGAIN || errno == EWOULDBLOCK) break;
        else if (errno != EINTR) p->dead = 1;
    }
}

static void accept_players(int tcp_fd, size_t *next_slot) {
    for (int fd; (fd = accept(tcp_fd, NULL, NULL)) >= 0; ) {
        Player p = {.fd = fd, .slot = (*next_slot)++, .last_udp = now_ms() - INPUT_TIMEOUT_MS};
        fprintf(stderr, "[INFO] tcp connection accepted: slot=%zu\n", p.slot);
        fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
        if (!spawn_position(p.pos)) { close(fd); continue; }
        if (player_count == player_cap) {
            player_cap = player_cap ? player_cap * 2 : 16;
            players = grow(players, player_cap * sizeof(Player));
        }
        players[player_count++] = p;
    }
}

static void read_inputs(int udp_fd) {
    char buf[256];
    for (ssize_t n; (n = recvfrom(udp_fd, buf, sizeof(buf), 0, NULL, NULL)) >= 0; ) {
        Str s = {buf, (size_t)n};
        long long id, seq, mv;
        double yaw, pitch;
        if (!utf8_valid(s.p, s.len)) continue;
        Str kind = next_token(&s);
        if (kind.len != 5 || memcmp(kind.p, "INPUT", 5) != 0 ||
            !parse_int(next_token(&s), 0, UINT_MAX, &id) ||
            !parse_int(next_token(&s), 0, UINT_MAX, &seq) ||
            !parse_int(next_token(&s), 0, 63, &mv) ||
            !parse_double(next_token(&s), &yaw) || !parse_double(next_token(&s), &pitch)) continue;
        for (size_t i = 0; i < player_count; i++) {
            Player *p = &players[i];
            if (p->active && !p->dead && p->id == id && seq > p->seq) {
                p->seq = (unsigned int)seq; p->move_mask = (int)mv;
                p->yaw = yaw; p->pitch = pitch; p->last_udp = now_ms();
                break;
            }
        }
    }
}

static void remove_dead(void) {
    for (size_t i = 0; i < player_count; ) {
        if (!players[i].dead) { i++; continue; }
        Player p = players[i];
        players[i] = players[--player_count];
        close(p.fd);
        free(p.in.p);
        if (p.active) {
            fprintf(stderr, "[INFO] player left: id=%u name=%s slot=%zu\n", p.id, p.name, p.slot);
            broadcast_fmt("LEAVE %u\n", p.id);
        } else {
            fprintf(stderr, "[INFO] connection closed before join: slot=%zu\n", p.slot);
        }
    }
}

static int bind_socket(const char *host, int port, int type) {
    struct addrinfo hints = {.ai_family = AF_UNSPEC, .ai_socktype = type}, *list;
    char service[8];
    int fd = -1, opt = 1;
    snprintf(service, sizeof(service), "%d", port);
    int err = getaddrinfo(host, service, &hints, &list);
    if (err) { fprintf(stderr, "invalid listen addr: %s: %s\n", host, gai_strerror(err)); return -1; }
    for (struct addrinfo *a = list; a && fd < 0; a = a->ai_next) {
        fd = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
        if (fd < 0) continue;
        if (type == SOCK_STREAM) setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &opt, sizeof(opt));
        if (bind(fd, a->ai_addr, a->ai_addrlen) || (type == SOCK_STREAM && listen(fd, 128))) {
            int saved = errno;
            close(fd);
            errno = saved;
            fd = -1;
        }
    }
    freeaddrinfo(list);
    if (fd < 0) { perror(type == SOCK_STREAM ? "tcp" : "udp"); return -1; }
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL, 0) | O_NONBLOCK);
    return fd;
}

static int bound_port(int fd) {
    struct sockaddr_storage addr;
    socklen_t len = sizeof(addr);
    if (getsockname(fd, (struct sockaddr *)&addr, &len)) return -1;
    return ntohs(addr.ss_family == AF_INET6 ? ((struct sockaddr_in6 *)&addr)->sin6_port
                                            : ((struct sockaddr_in *)&addr)->sin_port);
}

static const char *option(int argc, char **argv, int *i, const char *name) {
    size_t n = strlen(name);
    if (strncmp(argv[*i], name, n) != 0) return NULL;
    if (argv[*i][n] == '=') return argv[*i] + n + 1;
    return argv[*i][n] == '\0' && *i + 1 < argc ? argv[++*i] : NULL;
}

int main(int argc, char **argv) {
    static const char *usage = "Usage: %s [--listen <LISTEN>] [--port <PORT>] [--world <WORLD>]\n";
    const char *listen_addr = "0.0.0.0", *world_path = HOME;
    long long port = 46000;

    for (int i = 1; i < argc; i++) {
        const char *v;
        if (!strcmp(argv[i], "--help") || !strcmp(argv[i], "-h")) { printf(usage, argv[0]); return 0; }
        if ((v = option(argc, argv, &i, "--listen"))) listen_addr = v;
        else if ((v = option(argc, argv, &i, "--world"))) world_path = v;
        else if (!(v = option(argc, argv, &i, "--port")) ||
                 !parse_int((Str){v, strlen(v)}, 0, 65535, &port)) {
            fprintf(stderr, usage, argv[0]);
            return 2;
        }
    }

    signal(SIGINT, on_sig);
    signal(SIGTERM, on_sig);
    signal(SIGPIPE, SIG_IGN);

    char *path = prepare_world(world_path);
    FILE *save = path ? load_world(path) : NULL;
    if (!save) return 1;
    fprintf(stderr, "[INFO] loaded world from %s\n", path);

    int tcp_fd = bind_socket(listen_addr, (int)port, SOCK_STREAM);
    if (tcp_fd < 0) return 1;
    port = bound_port(tcp_fd);
    int udp_fd = bind_socket(listen_addr, (int)port, SOCK_DGRAM);
    if (udp_fd < 0) return 1;
    fprintf(stderr, "[INFO] server started on %s (TCP/UDP %d)\n", listen_addr, (int)port);

    unsigned int next_id = 0;
    size_t next_slot = 0;
    unsigned long long next_tick = now_ms() + TICK_MS;

    while (running) {
        accept_players(tcp_fd, &next_slot);
        read_inputs(udp_fd);
        for (size_t i = 0; i < player_count; i++) read_player(&players[i], (int)port, &next_id, save);
        remove_dead();

        unsigned long long t = now_ms();
        if (t >= next_tick) {
            for (size_t i = 0; i < player_count; i++) {
                Player *p = &players[i];
                if (!p->active || p->dead) continue;
                if (t - p->last_udp < INPUT_TIMEOUT_MS) step_move(p);
                broadcast_fmt("POS %u %.3f %.3f %.3f %.2f %.2f\n",
                              p->id, p->pos[0], p->pos[1], p->pos[2], p->yaw, p->pitch);
            }
            next_tick = t + TICK_MS;
        }
        sleep_ms(2);
    }

    for (size_t i = 0; i < player_count; i++) { close(players[i].fd); free(players[i].in.p); }
    free(players);
    free(path);
    fclose(save);
    close(tcp_fd); close(udp_fd);
    return 0;
}
