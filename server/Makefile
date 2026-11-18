BUILD ?= ../target/voxst-server
CFLAGS ?= -O2
CPPFLAGS += -D_POSIX_C_SOURCE=200809L
WARNINGS = -std=c11 -Wall -Wextra -Wpedantic
LDLIBS += -lm

CORE = protocol.c world.c
HEADERS = protocol.h world.h

.PHONY: check
check: $(BUILD)/test-core
	$(BUILD)/test-core

$(BUILD)/test-core: tests/core.c $(CORE) $(HEADERS)
	mkdir -p $(BUILD)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) $(LDFLAGS) -I. tests/core.c $(CORE) $(LDLIBS) -o $@
