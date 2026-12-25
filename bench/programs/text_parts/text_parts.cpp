// The C++ version of text_parts.grz, with std::string_view. The standard
// library has no function for spaces in UTF-8, so `space` knows the ones of
// the input: those of ASCII and U+3000.
#include <iostream>
#include <string>
#include <string_view>

using std::string_view;

static size_t space(string_view s, size_t at) {
    unsigned char c = s[at];
    if (c == ' ' || (c >= '\t' && c <= '\r')) {
        return 1;
    }
    return s.substr(at, 3) == "\u3000" ? 3 : 0;
}

static string_view trim(string_view s) {
    while (!s.empty() && space(s, 0) > 0) {
        s.remove_prefix(space(s, 0));
    }
    while (!s.empty()) {
        if (space(s, s.size() - 1) == 1) {
            s.remove_suffix(1);
        } else if (s.ends_with("\u3000")) {
            s.remove_suffix(3);
        } else {
            break;
        }
    }
    return s;
}

static size_t count_words(string_view s) {
    size_t words = 0;
    bool inside = false;
    for (size_t at = 0; at < s.size();) {
        size_t size = space(s, at);
        if (size == 0 && !inside) {
            words++;
        }
        inside = size == 0;
        at += size == 0 ? 1 : size;
    }
    return words;
}

static std::string replace(string_view s, string_view from, string_view to) {
    std::string out;
    size_t at = 0;
    for (size_t next; (next = s.find(from, at)) != s.npos; at = next + from.size()) {
        out += s.substr(at, next - at);
        out += to;
    }
    out += s.substr(at);
    return out;
}

int main() {
    std::ios::sync_with_stdio(false);
    std::string input;
    std::getline(std::cin, input);
    unsigned rounds = std::stoul(input);
    std::getline(std::cin, input);
    unsigned lines = std::stoul(input);
    std::string settings;
    for (unsigned i = 0; i < lines && std::getline(std::cin, input); i++) {
        settings += input;
        settings += '\n';
    }

    size_t names = 0, found = 0, words = 0, parts = 0, total = 0;
    for (unsigned round = 0; round < rounds; round++) {
        string_view rest = settings;
        while (!rest.empty()) {
            size_t end = rest.find('\n');
            string_view line = trim(rest.substr(0, end));
            rest.remove_prefix(end + 1);
            if (line.empty() || line.starts_with('#')) {
                continue;
            }
            size_t at = line.find('=');
            if (at == line.npos) {
                continue;
            }
            string_view key = trim(line.substr(0, at));
            string_view value = trim(line.substr(at + 1));
            names += key.size();
            if (value.find("cidade") != value.npos) {
                found++;
            }
            words += count_words(value);
            for (size_t from = 0;;) {
                size_t comma = value.find(',', from);
                parts += trim(value.substr(from, comma - from)).size();
                if (comma == value.npos) {
                    break;
                }
                from = comma + 1;
            }
            total += replace(value, " de ", " da antiga ").size();
        }
    }
    std::cout << names << ' ' << found << ' ' << words << ' ' << parts << ' ' << total << '\n';
}
