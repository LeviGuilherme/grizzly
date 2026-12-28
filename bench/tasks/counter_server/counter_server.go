// The counter server of Chapter 27 of the book: one goroutine reads and
// understands the commands, and main has the values and answers. The input is
// ready from the start, so it works as fast as it can, and an empty line ends
// it too.
package main

import (
	"bufio"
	"errors"
	"math"
	"os"
	"strconv"
	"strings"
	"time"
)

type verb int

const (
	set verb = iota
	add
	get
	del
	quit
)

type command struct {
	verb  verb
	name  string
	value int32
}

var (
	errEmpty     = errors.New("")
	errUnknown   = errors.New("unknown command")
	errBadName   = errors.New("no name, or one too long")
	errBadNumber = errors.New("not a number")
)

func takeWord(rest string) (word, after string) {
	rest = strings.TrimLeft(rest, " ")
	if end := strings.IndexByte(rest, ' '); end >= 0 {
		return rest[:end], rest[end:]
	}
	return rest, ""
}

func parse(line string) (command, error) {
	word, rest := takeWord(line)
	var c command
	switch word {
	case "":
		return c, errEmpty
	case "quit":
		c.verb = quit
		return c, nil
	case "get":
		c.verb = get
	case "del":
		c.verb = del
	case "set":
		c.verb = set
	case "add":
		c.verb = add
	default:
		return c, errUnknown
	}
	c.name, rest = takeWord(rest)
	if c.name == "" || len(c.name) > 16 {
		return c, errBadName
	}
	if c.verb == set || c.verb == add {
		word, _ = takeWord(rest)
		value, err := strconv.ParseInt(word, 10, 32)
		if err != nil {
			return c, errBadNumber
		}
		c.value = int32(value)
	}
	return c, nil
}

type store map[string]int32

const room = 64

func (s store) put(name string, value int32) string {
	if _, there := s[name]; !there && len(s) == room {
		return "no room for more names"
	}
	s[name] = value
	return "ok"
}

func (s store) apply(c command) string {
	switch c.verb {
	case set:
		return s.put(c.name, c.value)
	case add:
		sum := int64(s[c.name]) + int64(c.value)
		if sum > math.MaxInt32 || sum < math.MinInt32 {
			return "the number does not fit"
		}
		return s.put(c.name, int32(sum))
	case get:
		value, there := s[c.name]
		if !there {
			return "not there"
		}
		return strconv.Itoa(int(value))
	case del:
		if _, there := s[c.name]; !there {
			return "not there"
		}
		delete(s, c.name)
	}
	return "ok"
}

func read(output chan<- command) {
	defer close(output)
	input := bufio.NewScanner(os.Stdin)
	for input.Scan() {
		c, err := parse(input.Text())
		if err == errEmpty {
			return
		}
		if err != nil {
			os.Stdout.WriteString(err.Error() + "\n")
			continue
		}
		if c.verb == quit {
			return
		}
		output <- c
	}
}

func main() {
	commands := make(chan command, 8)
	go read(commands)
	values := store{}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	second := time.NewTicker(time.Second)
	for {
		select {
		case c, ok := <-commands:
			if !ok {
				out.WriteString("bye\n")
				return
			}
			out.WriteString(values.apply(c))
			out.WriteByte('\n')
		case <-second.C:
			values.apply(command{add, "uptime", 1})
		}
	}
}
