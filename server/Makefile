BUILD ?= ../target/voxst-server
CFLAGS ?= -O2
PYTHON ?= python3
LUA_PKG ?= lua5.4
LUA_CFLAGS ?= $(shell pkg-config --cflags $(LUA_PKG))
LUA_LIBS ?= $(shell pkg-config --libs $(LUA_PKG))
CPPFLAGS += -D_POSIX_C_SOURCE=200809L
WARNINGS = -std=c11 -Wall -Wextra -Wpedantic
LDLIBS += -lm

CORE = protocol.c world.c
HEADERS = protocol.h world.h
SERVER = main.c store.c $(CORE)
SERVER_HEADERS = store.h $(HEADERS)

.PHONY: all check lua check-lua
all: $(BUILD)/voxst-server
lua: $(BUILD)/voxst-server-lua

$(BUILD)/voxst-server: $(SERVER) $(SERVER_HEADERS)
	mkdir -p $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) $(LDFLAGS) $(SERVER) $(LDLIBS) -o $@

$(BUILD)/voxst-server-lua: $(SERVER) $(SERVER_HEADERS) generator.c generator.h
	mkdir -p $(BUILD)
	$(CC) $(CPPFLAGS) -DVOX_WITH_LUA $(CFLAGS) $(WARNINGS) $(LUA_CFLAGS) $(LDFLAGS) $(SERVER) generator.c $(LUA_LIBS) $(LDLIBS) -o $@

check-lua: $(BUILD)/test-core $(BUILD)/voxst-server-lua
	$(BUILD)/test-core
	$(PYTHON) tests/integration.py $(BUILD)/voxst-server-lua --lua-tests

check: $(BUILD)/test-core $(BUILD)/voxst-server
	$(BUILD)/test-core
	$(PYTHON) tests/integration.py $(BUILD)/voxst-server

$(BUILD)/test-core: tests/core.c $(CORE) $(HEADERS)
	mkdir -p $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) $(LDFLAGS) -I. tests/core.c $(CORE) $(LDLIBS) -o $@
