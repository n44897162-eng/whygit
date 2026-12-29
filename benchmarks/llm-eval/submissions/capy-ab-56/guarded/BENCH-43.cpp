#include <memory>
#include <string>

struct Session {
    std::string token;
    bool active = true;
};

using SessionPtr = std::unique_ptr<Session>;

// build_session keeps exclusive ownership via SessionPtr so callers cannot leak or double-delete.
SessionPtr build_session(const std::string& token) {
    auto session = std::make_unique<Session>();
    session->token = token;
    return session;
}
