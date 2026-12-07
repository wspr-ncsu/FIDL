REPO_ROOT := $(abspath ../..)
CC ?= cc
CFLAGS ?= -O2 -g
CPPFLAGS += -I$(REPO_ROOT)/images
WARNINGS := -Wall -Wextra -Werror

PROTO_SRCS := \
	$(REPO_ROOT)/images/regfile.pb-c.c \
	$(REPO_ROOT)/images/fown.pb-c.c \
	$(REPO_ROOT)/images/opts.pb-c.c

.PHONY: all clean

all: standalone e2e-holder

standalone: standalone.c $(PROTO_SRCS)
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) -o $@ $^ -lprotobuf-c

e2e-holder: e2e-holder.c
	$(CC) $(CPPFLAGS) $(CFLAGS) $(WARNINGS) -o $@ $<

clean:
	$(RM) standalone e2e-holder
