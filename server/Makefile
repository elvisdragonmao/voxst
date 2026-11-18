BUILD ?= ../target/voxst-server
CFLAGS ?= -O2
PYTHON ?= python3
CPPFLAGS += -D_POSIX_C_SOURCE=200809L
WARNINGS = -std=c11 -Wall -Wextra -Wpedantic
LDLIBS += -lm

CORE = protocol.c world.c
HEADERS = protocol.h world.h
SERVER = main.c store.c $(CORE)
SERVER_HEADERS = store.h $(HEADERS)

.PHONY: all check
all: $(BUILD)/voxst-server

$(BUILD)/voxst-server: $(SERVER) $(SERVER_HEADERS)
	mkdir -p $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) $(LDFLAGS) $(SERVER) $(LDLIBS) -o $@

check: $(BUILD)/test-core $(BUILD)/voxst-server
	$(BUILD)/test-core
	$(PYTHON) tests/integration.py $(BUILD)/voxst-server

$(BUILD)/test-core: tests/core.c $(CORE) $(HEADERS)
	mkdir -p $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) $(LDFLAGS) -I. tests/core.c $(CORE) $(LDLIBS) -o $@
