#include "generator.h"

#include <lauxlib.h>
#include <lua.h>
#include <lualib.h>

#include <stdio.h>
#include <string.h>

#if LUA_VERSION_NUM < 504
#error The Voxst map generator requires Lua 5.4 or newer
#endif

enum {
    HOOK_INTERVAL = 1000,
    GENERATOR_HOOK_LIMIT = 20000,
};

typedef struct {
    VoxWorld *world;
    unsigned remaining_hooks;
} Generator;

static Generator *generator(lua_State *lua)
{
    return *(Generator **)lua_getextraspace(lua);
}

static void count_instructions(lua_State *lua, lua_Debug *info)
{
    (void)info;
    if (--generator(lua)->remaining_hooks == 0)
        luaL_error(lua, "map generator exceeded its instruction limit");
}

static int set_block(lua_State *lua)
{
    lua_Integer x = luaL_checkinteger(lua, 1);
    lua_Integer y = luaL_checkinteger(lua, 2);
    lua_Integer z = luaL_checkinteger(lua, 3);
    lua_Integer block = luaL_checkinteger(lua, 4);
    if (x < VOX_X_MIN || x > VOX_X_MAX || y < VOX_Y_MIN || y > VOX_Y_MAX ||
        z < VOX_Z_MIN || z > VOX_Z_MAX || block < VOX_AIR || block > VOX_PLANKS)
        return luaL_error(lua, "set_block received an invalid coordinate or block ID");

    vox_world_set(generator(lua)->world, (VoxCell){(int)x, (int)y, (int)z}, (uint8_t)block);
    return 0;
}

static void expose_integer(lua_State *lua, const char *name, int value)
{
    lua_pushinteger(lua, value);
    lua_setglobal(lua, name);
}

static bool run_generator(lua_State *lua, const char *path, int64_t seed)
{
    luaL_requiref(lua, LUA_MATHLIBNAME, luaopen_math, 1);
    lua_getfield(lua, -1, "randomseed");
    lua_pushinteger(lua, (lua_Integer)seed);
    lua_pushinteger(lua, 0);
    if (lua_pcall(lua, 2, 0, 0) != LUA_OK)
        return false;
    lua_pop(lua, 1);

    lua_pushcfunction(lua, set_block);
    lua_setglobal(lua, "set_block");
    expose_integer(lua, "AIR", VOX_AIR);
    expose_integer(lua, "DIRT", VOX_DIRT);
    expose_integer(lua, "GRASS", VOX_GRASS);
    expose_integer(lua, "LOG", VOX_LOG);
    expose_integer(lua, "PLANKS", VOX_PLANKS);

    lua_sethook(lua, count_instructions, LUA_MASKCOUNT, HOOK_INTERVAL);
    if (luaL_loadfilex(lua, path, "t") != LUA_OK || lua_pcall(lua, 0, 0, 0) != LUA_OK)
        return false;
    if (lua_getglobal(lua, "generate") != LUA_TFUNCTION) {
        lua_pushliteral(lua, "map script must define generate(seed)");
        return false;
    }
    lua_pushinteger(lua, (lua_Integer)seed);
    return lua_pcall(lua, 1, 0, 0) == LUA_OK;
}

bool vox_generate_lua(VoxWorld *world, const char *path, int64_t seed)
{
    lua_State *lua = luaL_newstate();
    if (!lua) {
        fputs("Could not allocate Lua state\n", stderr);
        return false;
    }

    memset(world, 0, sizeof(*world));
    Generator context = {world, GENERATOR_HOOK_LIMIT};
    *(Generator **)lua_getextraspace(lua) = &context;
    bool success = run_generator(lua, path, seed);
    if (!success) {
        const char *reason = lua_tostring(lua, -1);
        fprintf(stderr, "Map generator %s: %s\n", path, reason ? reason : "Lua error");
    }
    lua_close(lua);
    return success;
}
