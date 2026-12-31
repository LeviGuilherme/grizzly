# The project as it was, and with one of its files written in Grizzly:
#   make check
#   make check CRC=crc/build/libcrc.a
CFLAGS = -std=c11 -O2 -Wall -Wextra
CRC = crc.c

check: tests/check.c frame.c $(CRC)
	$(CC) $(CFLAGS) -o checked $^
	./checked

crc/build/libcrc.a: crc/src/lib.grz
	grizzly build crc --lib --release

.PHONY: check
