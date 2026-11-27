// The Sender's own log (#280, spec #264, ADR 0054): a small capped text file in the app's log folder, so a problem
// report can say what the Sender did inside Resolve (its load, the Resolve and OFX host versions, the GPU path, the
// Feed, ring growth, drops, connects and errors). The app reads its last lines (app/src/sender_log.rs).
//
// Header only, so every Sender source file shares one logger and the build lists stay as they are. Like a log book
// with two pages: when the current page is full it becomes the previous page and the oldest page is thrown away, so
// the log can never take more than kCapBytes.
//
// ADR 0003: logging never waits. It is for rare events (the callers rate-limit the frequent ones), takes its lock
// with try_lock and gives the line up when another thread holds it, and ignores every file error.
//
// A line is `<UTC time> <LEVEL> sender: <message>`, the app log's shape with the module `sender`, so the Report
// seam can pull warnings and errors out of both with one rule.
#ifndef SCOPECREEP_SENDER_LOG_H
#define SCOPECREEP_SENDER_LOG_H

#include "platform.h"

#include <cctype>
#include <cstdarg>
#include <cstddef>
#include <cstdio>
#include <cstring>
#include <ctime>
#include <mutex>
#include <string>

#ifndef _WIN32
#include <sys/stat.h>
#include <sys/types.h>
#endif

namespace scopecreep {
namespace sender_log {

// What the two pages may hold together. Small: the app puts only the last lines in a report.
constexpr long kCapBytes = 256 * 1024;
constexpr const char* kFile = "sender.log";
constexpr const char* kPreviousFile = "sender.previous.log";
// Tests (and anyone who wants the log elsewhere) set this to a folder; it replaces the platform's.
constexpr const char* kFolderEnv = "SCOPECREEP_SENDER_LOG_DIR";

enum class Level { Info, Warn, Error };

#ifdef _WIN32
using Str = std::wstring;  // Windows paths are wide: a user name may not fit the ANSI code page
constexpr wchar_t kSep = L'\\';
inline Str lit(const char* ascii) { return Str(ascii, ascii + std::strlen(ascii)); }
inline Str env(const char* name)
{
    const Str wname = lit(name);
    Str value(256, L'\0');
    for (;;) {
        const DWORD n = GetEnvironmentVariableW(wname.c_str(), &value[0], (DWORD)value.size());
        if (n == 0) return Str();
        if (n < value.size()) return value.substr(0, n);
        value.assign(n, L'\0');
    }
}
#else
using Str = std::string;
constexpr char kSep = '/';
inline Str lit(const char* ascii) { return ascii; }
inline Str env(const char* name) { return envValue(name); }
#endif

// The folder the app keeps its log in (app/src/platform: settings folder + logs), or empty when there is none.
inline Str folder()
{
    if (Str over = env(kFolderEnv); !over.empty()) return over;
#if defined(_WIN32)
    const Str base = env("APPDATA");
    return base.empty() ? Str() : base + lit("\\ScopeCreep\\logs");
#elif defined(__APPLE__)
    const Str home = env("HOME");
    return home.empty() ? Str() : home + lit("/Library/Application Support/ScopeCreep/logs");
#else
    Str base = env("XDG_CONFIG_HOME");
    if (base.empty()) {
        const Str home = env("HOME");
        if (home.empty()) return Str();
        base = home + lit("/.config");
    }
    return base + lit("/scopecreep/logs");
#endif
}

inline void makeFolders(const Str& dir)
{
    for (size_t i = 1; i <= dir.size(); ++i) {
        if (i != dir.size() && dir[i] != kSep) continue;
        const Str part = dir.substr(0, i);
#ifdef _WIN32
        CreateDirectoryW(part.c_str(), nullptr);
#else
        mkdir(part.c_str(), 0755);
#endif
    }
}

inline FILE* openAppend(const Str& path)
{
#ifdef _WIN32
    return _wfopen(path.c_str(), L"ab");
#else
    return std::fopen(path.c_str(), "ab");
#endif
}

inline void makePrevious(const Str& current, const Str& previous)
{
#ifdef _WIN32
    MoveFileExW(current.c_str(), previous.c_str(), MOVEFILE_REPLACE_EXISTING);
#else
    std::rename(current.c_str(), previous.c_str());  // replaces the old previous page
#endif
}

inline const char* levelText(Level l) { return l == Level::Error ? "ERROR" : l == Level::Warn ? "WARN" : "INFO"; }

// Append one finished line (no newline in `message`) to the log in `dir`, rolling the pages when the current one
// is full. True when it was written.
inline bool append(const Str& dir, Level level, const std::string& message)
{
    if (dir.empty()) return false;
    char stamp[32];
    const std::time_t now = std::time(nullptr);
    std::tm utc;
#ifdef _WIN32
    gmtime_s(&utc, &now);
#else
    gmtime_r(&now, &utc);
#endif
    std::strftime(stamp, sizeof stamp, "%Y-%m-%dT%H:%M:%SZ", &utc);
    const std::string line = std::string(stamp) + " " + levelText(level) + " sender: " + message + "\n";

    makeFolders(dir);
    const Str current = dir + kSep + lit(kFile);
    FILE* f = openAppend(current);
    if (!f) return false;
    std::fseek(f, 0, SEEK_END);
    const long size = std::ftell(f);
    if (size > 0 && size + (long)line.size() > kCapBytes / 2) {
        std::fclose(f);
        makePrevious(current, dir + kSep + lit(kPreviousFile));
        f = openAppend(current);
        if (!f) return false;
    }
    const bool ok = std::fwrite(line.data(), 1, line.size(), f) == line.size();
    std::fclose(f);
    return ok;
}

// Write a line to the log (printf-style). Never waits for another writer.
inline void write(Level level, const char* format, ...)
{
    char message[600];
    va_list args;
    va_start(args, format);
    std::vsnprintf(message, sizeof message, format, args);
    va_end(args);
    for (char* c = message; *c; ++c)
        if (*c == '\n' || *c == '\r') *c = ' ';
    static std::mutex mu;
    if (!mu.try_lock()) return;
    append(folder(), level, message);
    mu.unlock();
}

// The `host` line: what Resolve (or whatever host this is) called itself. `version` is the host's OfxPropVersion
// numbers (Resolve gives 21,2,0,6: Stage 0, docs/findings/04-probe-sender.md), `label` its version label and `api`
// the OFX API version it implements. The Resolve version is read only from a host whose name says it is Resolve.
inline std::string hostSummary(const std::string& name, const std::string& label, const int* version, int versionCount, const std::string& api)
{
    std::string numbers;
    for (int i = 0; i < versionCount; ++i) numbers += (i ? "." : "") + std::to_string(version[i]);
    std::string lower = name;
    for (char& c : lower) c = (char)std::tolower((unsigned char)c);
    std::string resolve = "unknown";
    if (lower.find("resolve") != std::string::npos) resolve = !numbers.empty() ? numbers : !label.empty() ? label : "unknown";
    auto word = [](const std::string& s) {
        std::string t = s.empty() ? "unknown" : s;
        for (char& c : t)
            if (c == ' ') c = '_';
        return t;
    };
    return "host name=" + word(name) + " resolve=" + word(resolve) + " ofx_api=" + word(api);
}

}  // namespace sender_log
}  // namespace scopecreep

#endif
