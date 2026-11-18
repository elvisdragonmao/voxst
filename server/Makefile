BUILD ?= ../target/voxst-server
CFLAGS ?= -O2
PYTHON ?= python3
CPPFLAGS += -D_POSIX_C_SOURCE=200809L
WARNINGS = -std=c11 -Wall -Wextra -Wpedantic
LDLIBS += -lm

CORE = protocol.c world.c
HEADERS = protocol.h world.h

.PHONY: all check
all: $(BUILD)/voxst-server

$(BUILD)/voxst-server: main.c $(CORE) $(HEADERS)
	mkdir -p $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) $(LDFLAGS) main.c $(CORE) $(LDLIBS) -o $@

check: $(BUILD)/test-core $(BUILD)/voxst-server
	$(BUILD)/test-core
	$(PYTHON) tests/integration.py $(BUILD)/voxst-server

$(BUILD)/test-core: tests/core.c $(CORE) $(HEADERS)
	mkdir -p $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) $(LDFLAGS) -I. tests/core.c $(CORE) $(LDLIBS) -o $@
